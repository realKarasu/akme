//! The Disk space page on Windows: listing folders fast, the drives, the folder picker and the
//! Recycle Bin.
//!
//! A folder is listed with FindFirstFileExW in its basic mode (no short 8.3 names) and with large
//! fetches, which asks the file system for bigger batches per call. Paths go through the `\\?\`
//! prefix so folders deeper than 260 characters still open.

use crate::diskmap::{Drive, Entry};
use std::ffi::c_void;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, MAX_PATH};
use windows::Win32::Storage::FileSystem::{
    FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW, GetDiskFreeSpaceExW, GetDriveTypeW,
    GetLogicalDrives, GetVolumeInformationW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FIND_FIRST_EX_LARGE_FETCH,
    WIN32_FIND_DATAW,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_WANTNUKEWARNING, FOS_FORCEFILESYSTEM,
    FOS_PICKFOLDERS, FO_DELETE, SHFILEOPSTRUCTW, SIGDN_FILESYSPATH,
};

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
const IO_REPARSE_TAG_SYMLINK: u32 = 0xA000_000C;
/// ERROR_CANCELLED as an HRESULT: the user closed the dialog.
const CANCELLED: i32 = 0x8007_04C7_u32 as i32;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// `C:\dir` gives `\\?\C:\dir\*`, `\\server\share` gives `\\?\UNC\server\share\*`.
fn search_pattern(path: &Path) -> Vec<u16> {
    let raw: Vec<u16> = path.as_os_str().encode_wide().collect();
    let text = String::from_utf16_lossy(&raw);
    let mut out: Vec<u16> = if text.starts_with(r"\\?\") {
        raw
    } else if let Some(rest) = text.strip_prefix(r"\\") {
        r"\\?\UNC\".encode_utf16().chain(rest.encode_utf16()).collect()
    } else {
        r"\\?\".encode_utf16().chain(raw).collect()
    };
    if out.last() != Some(&(b'\\' as u16)) {
        out.push(b'\\' as u16);
    }
    out.extend([b'*' as u16, 0]);
    out
}

/// What one folder holds, without `.` and `..`.
pub fn list_dir(path: &Path) -> io::Result<Vec<Entry>> {
    let pattern = search_pattern(path);
    let mut data = WIN32_FIND_DATAW::default();
    let handle = unsafe {
        FindFirstFileExW(
            PCWSTR(pattern.as_ptr()),
            FindExInfoBasic,
            &mut data as *mut _ as *mut c_void,
            FindExSearchNameMatch,
            None,
            FIND_FIRST_EX_LARGE_FETCH,
        )
    }
    .map_err(|e| io::Error::from_raw_os_error(e.code().0 & 0xFFFF))?;

    let mut out = Vec::new();
    loop {
        let len = data.cFileName.iter().position(|&c| c == 0).unwrap_or(data.cFileName.len());
        let name = &data.cFileName[..len];
        let dots = name == [b'.' as u16] || name == [b'.' as u16, b'.' as u16];
        if !dots {
            let attrs = data.dwFileAttributes;
            let dir = attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
            // OneDrive and other cloud folders are reparse points too: they are opened.
            let reparse = attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
            let link = dir && reparse && matches!(data.dwReserved0, IO_REPARSE_TAG_MOUNT_POINT | IO_REPARSE_TAG_SYMLINK);
            let size = if dir { 0 } else { ((data.nFileSizeHigh as u64) << 32) | data.nFileSizeLow as u64 };
            out.push(Entry { name: String::from_utf16_lossy(name), dir, size, link });
        }
        if unsafe { FindNextFileW(handle, &mut data) }.is_err() {
            break;
        }
    }
    unsafe {
        let _ = FindClose(handle);
    }
    Ok(out)
}

/// Fixed and removable drives with their space.
pub fn drives() -> Vec<Drive> {
    let mask = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();
    for i in 0..26u8 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let path = format!("{}:\\", (b'A' + i) as char);
        let root = wide(&path);
        let kind = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
        if kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE {
            continue;
        }
        let (mut free, mut total) = (0u64, 0u64);
        if unsafe { GetDiskFreeSpaceExW(PCWSTR(root.as_ptr()), None, Some(&mut total), Some(&mut free)) }.is_err() {
            // An empty card reader slot.
            continue;
        }
        let mut label = [0u16; MAX_PATH as usize + 1];
        let mut fs = [0u16; MAX_PATH as usize + 1];
        let _ = unsafe { GetVolumeInformationW(PCWSTR(root.as_ptr()), Some(&mut label), None, None, None, Some(&mut fs)) };
        out.push(Drive { path, label: from_wide(&label), fs: from_wide(&fs), removable: kind == DRIVE_REMOVABLE, total, free });
    }
    out
}

fn from_wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Asks for one folder. None when the user cancels. Call it off the UI thread.
pub fn pick_folder(owner: Option<isize>) -> Result<Option<String>, String> {
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let result = (|| -> windows::core::Result<Option<String>> {
        let dialog: IFileOpenDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)? };
        unsafe {
            let options = dialog.GetOptions()?;
            dialog.SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            dialog.SetTitle(w!("Pick a folder to scan"))?;
        }
        let owner = owner.map(|h| HWND(h as *mut _));
        match unsafe { dialog.Show(owner) } {
            Err(e) if e.code().0 == CANCELLED => return Ok(None),
            other => other?,
        }
        let item = unsafe { dialog.GetResult()? };
        let name = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH)? };
        let path = unsafe { name.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(name.0 as *const _)) };
        Ok(Some(path).filter(|p| !p.is_empty()))
    })();
    if com {
        unsafe { CoUninitialize() };
    }
    result.map_err(|e| format!("The folder picker did not work: {}", e.message()))
}

/// Sends a file or folder to the Recycle Bin. When it is too big for the bin, Windows asks
/// before deleting it for good, so nothing is ever erased without a question.
pub fn recycle(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("This item is no longer there.".into());
    }
    // The list of paths ends with two zeros.
    let mut from: Vec<u16> = path.as_os_str().encode_wide().collect();
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_WANTNUKEWARNING.0) as u16,
        ..Default::default()
    };
    let code = unsafe { SHFileOperationW(&mut op) };
    if op.fAnyOperationsAborted.as_bool() {
        return Err("Nothing was deleted.".into());
    }
    match code {
        0 => Ok(()),
        0x20 | 0x7C => Err("Windows refused: the item is in use or protected.".into()),
        0x78 | 5 => Err("Windows refused: this needs administrator rights.".into()),
        n => Err(format!("Windows could not move it to the Recycle Bin (error {n:#x}).")),
    }
}

/// Opens Explorer with the item selected.
pub fn reveal(path: &Path) -> Result<(), String> {
    super::procs::reveal(&path.display().to_string())
}

pub fn admin() -> bool {
    super::procs::admin()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(v: Vec<u16>) -> String {
        String::from_utf16_lossy(&v[..v.len() - 1])
    }

    #[test]
    fn patterns() {
        assert_eq!(text(search_pattern(Path::new(r"C:\"))), r"\\?\C:\*");
        assert_eq!(text(search_pattern(Path::new(r"C:\Users\me"))), r"\\?\C:\Users\me\*");
        assert_eq!(text(search_pattern(Path::new(r"\\nas\share"))), r"\\?\UNC\nas\share\*");
        assert_eq!(text(search_pattern(Path::new(r"\\?\D:\x"))), r"\\?\D:\x\*");
    }

    #[test]
    fn lists_a_folder() {
        let root = std::env::temp_dir().join(format!("akme-diskmap-win-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("f.bin"), vec![1u8; 777]).unwrap();
        let mut got = list_dir(&root).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        got.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].name.as_str(), got[0].dir, got[0].size), ("f.bin", false, 777));
        assert_eq!((got[1].name.as_str(), got[1].dir, got[1].link), ("sub", true, false));
        assert!(list_dir(Path::new(r"C:\no\such\folder\here")).is_err());
    }
}
