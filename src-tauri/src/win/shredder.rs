use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Storage::FileSystem::{
    DeleteFileW, FindClose, FindFirstStreamW, FindNextStreamW, FindStreamInfoStandard, SetFileAttributesW, FILE_ATTRIBUTE_NORMAL,
    WIN32_FIND_STREAM_DATA,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH,
};
const CANCELLED: i32 = 0x8007_04C7_u32 as i32;
fn wide_null(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

fn from_wide_nul(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Opens the Windows multi-file picker so the user can add several files at once.
pub fn pick_files(owner: Option<isize>) -> Result<Vec<String>, String> {
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let result = (|| -> windows::core::Result<Vec<String>> {
        let dialog: IFileOpenDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)? };
        unsafe {
            let options = dialog.GetOptions()?;
            dialog.SetOptions(options | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT)?;
            dialog.SetTitle(w!("Pick files to shred"))?;
        }
        let owner = owner.map(|h| HWND(h as *mut _));
        match unsafe { dialog.Show(owner) } {
            Err(e) if e.code().0 == CANCELLED => return Ok(Vec::new()),
            other => other?,
        }
        let items = unsafe { dialog.GetResults()? };
        let count = unsafe { items.GetCount()? };
        let mut paths = Vec::with_capacity(count as usize);
        for idx in 0..count {
            let item = unsafe { items.GetItemAt(idx)? };
            let raw = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH)? };
            let text = unsafe { raw.to_string() }.unwrap_or_default();
            unsafe { CoTaskMemFree(Some(raw.0 as *const _)) };
            if !text.is_empty() {
                paths.push(text);
            }
        }
        Ok(paths)
    })();
    if com {
        unsafe { CoUninitialize() };
    }
    result.map_err(|e| format!("The file picker did not work: {}", e.message()))
}

fn list_alternate_streams(path: &Path) -> Vec<(String, u64)> {
    let mut data = WIN32_FIND_STREAM_DATA::default();
    let name = wide_null(path);
    let Ok(handle) = (unsafe { FindFirstStreamW(PCWSTR(name.as_ptr()), FindStreamInfoStandard, &mut data as *mut _ as *mut c_void, None) })
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    loop {
        let stream = from_wide_nul(&data.cStreamName);
        if !stream.is_empty() && !stream.eq_ignore_ascii_case("::$DATA") {
            let stream_name = stream.strip_suffix(":$DATA").or_else(|| stream.strip_suffix(":$data")).unwrap_or(&stream);
            if stream_name.starts_with(':') && stream_name.len() > 1 {
                let len = u64::try_from(data.StreamSize.max(0)).unwrap_or(0);
                out.push((stream_name.to_string(), len));
            }
        }
        if unsafe { FindNextStreamW(handle, &mut data as *mut _ as *mut c_void) }.is_err() {
            break;
        }
    }
    unsafe {
        let _ = FindClose(handle);
    }
    out
}

/// Counts non-default NTFS Alternate Data Streams attached to `path`.
pub fn count_streams(path: &Path) -> u32 {
    u32::try_from(list_alternate_streams(path).len()).unwrap_or(0)
}

/// Clears read-only/system attributes and overwrites + deletes every NTFS Alternate Data Stream on `path`.
pub fn prepare_and_wipe_streams(path: &Path) -> u32 {
    let wide = wide_null(path);
    unsafe {
        let _ = SetFileAttributesW(PCWSTR(wide.as_ptr()), FILE_ATTRIBUTE_NORMAL);
    }
    let mut wiped = 0u32;
    for (stream, len) in list_alternate_streams(path) {
        let mut full = path.as_os_str().to_os_string();
        full.push(&stream);
        let stream_path = PathBuf::from(&full);
        if let Ok(mut f) = OpenOptions::new().write(true).open(&stream_path) {
            if len > 0 {
                let zeros = vec![0u8; usize::try_from(len.min(64 * 1024)).unwrap_or(4096)];
                let mut left = len;
                while left > 0 {
                    let n = usize::try_from(left.min(zeros.len() as u64)).unwrap_or(zeros.len());
                    if f.write_all(&zeros[..n]).is_err() {
                        break;
                    }
                    left -= n as u64;
                }
            }
            let _ = f.set_len(0);
            let _ = f.sync_all();
        }
        let stream_wide = wide_null(&stream_path);
        if unsafe { DeleteFileW(PCWSTR(stream_wide.as_ptr())) }.is_ok() {
            wiped += 1;
        }
    }
    wiped
}

pub fn validate_file(path: &Path) -> Result<(), String> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION};
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }.map_err(|e| format!("{}: {e}", path.display()))?;
    if info.nNumberOfLinks != 1 {
        return Err(format!("{}: multiple hard links", path.display()));
    }
    Ok(())
}
