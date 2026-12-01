//! The Windows "Open" dialog, so the page gets a full path (a file picked in the webview has none).

use windows::core::w;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH};

/// ERROR_CANCELLED as an HRESULT: the user closed the dialog.
const CANCELLED: i32 = 0x8007_04C7_u32 as i32;

/// Asks for one file. None when the user cancels. Call it off the UI thread.
pub fn pick(owner: Option<isize>) -> Result<Option<String>, String> {
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let result = (|| -> windows::core::Result<Option<String>> {
        let dialog: IFileOpenDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)? };
        unsafe {
            let options = dialog.GetOptions()?;
            dialog.SetOptions(options | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST)?;
            dialog.SetTitle(w!("Pick a file to scan"))?;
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
    result.map_err(|e| format!("The Open dialog did not work: {}", e.message()))
}
