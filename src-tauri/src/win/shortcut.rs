//! Start menu and desktop shortcuts for an install made by the setup.
//!
//! An update from Luna runs the Akmē setup in update mode, which makes no shortcut, and
//! Luna's own shortcuts leave with Luna. Akmē makes them itself so the app stays findable.

use std::path::{Path, PathBuf};

use windows::core::{Interface, GUID, HSTRING};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, ShellLink, KNOWN_FOLDER_FLAG};

/// The name the setup gives the shortcuts, `PRODUCTNAME` in the installer.
const NAME: &str = "Akme";

/// Makes the Start menu shortcut when it is missing, and the desktop one when Luna had one.
/// Runs once per install, or on the start that moves Luna over; a shortcut the user deletes
/// later stays deleted. A shortcut that fails is tried again at the next start.
/// Does nothing outside a setup install (MSI, portable, dev build).
pub fn make(from_luna: bool, app_id: &str) {
    let Ok(exe) = std::env::current_exe() else { return };
    if !exe.parent().is_some_and(|d| d.join("uninstall.exe").exists()) {
        return;
    }
    let dir = crate::settings::data_dir();
    let marker = dir.join("shortcuts-made");
    // Luna's desktop shortcut leaves with Luna, so the wish for one is kept until it is made.
    let desktop_wanted = dir.join("shortcut-desktop-wanted");
    let Some(desktop) = known_folder(&FOLDERID_Desktop) else { return };
    // Looked at now: Luna's uninstaller, started right after, takes its shortcut away.
    if from_luna && desktop.join("Luna.lnk").exists() {
        let _ = std::fs::write(&desktop_wanted, b"");
    }
    let want_desktop = desktop_wanted.exists();
    if !from_luna && !want_desktop && marker.exists() {
        return;
    }
    let Some(programs) = known_folder(&FOLDERID_Programs) else { return };
    let app_id = app_id.to_string();
    std::thread::spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let start = (!from_luna && marker.exists()) || ensure(&programs.join(format!("{NAME}.lnk")), &exe, &app_id);
        let desk = !want_desktop || ensure(&desktop.join(format!("{NAME}.lnk")), &exe, &app_id);
        if com {
            unsafe { CoUninitialize() };
        }
        if start {
            let _ = std::fs::write(&marker, b"");
        }
        if want_desktop && desk {
            let _ = std::fs::remove_file(&desktop_wanted);
        }
    });
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let path = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as *const _));
        path
    }
}

/// Writes a shortcut to `target` at `link`, unless one is already there.
fn ensure(link: &Path, target: &Path, app_id: &str) -> bool {
    if link.exists() {
        return true;
    }
    write(link, target, app_id).is_ok()
}

fn write(link: &Path, target: &Path, app_id: &str) -> windows::core::Result<()> {
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell.SetPath(&HSTRING::from(target.as_os_str()))?;
        if let Some(dir) = target.parent() {
            shell.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
        }
        // The same app id the setup puts on its shortcuts, so the taskbar groups them with the window.
        let store: IPropertyStore = shell.cast()?;
        store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(app_id))?;
        store.Commit()?;
        shell.cast::<IPersistFile>()?.Save(&HSTRING::from(link.as_os_str()), true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_shortcut_once() {
        let dir = std::env::temp_dir().join(format!("akme-shortcut-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let link = dir.join("Test.lnk");
        let target = std::env::current_exe().unwrap();
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        assert!(ensure(&link, &target, "app.akme.test"));
        let first = std::fs::metadata(&link).unwrap().modified().unwrap();
        assert!(ensure(&link, &target, "app.akme.test"));
        assert_eq!(std::fs::metadata(&link).unwrap().modified().unwrap(), first);
        if com {
            unsafe { CoUninitialize() };
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn finds_the_start_menu() {
        let programs = known_folder(&FOLDERID_Programs).unwrap();
        assert!(programs.ends_with(r"Start Menu\Programs"));
    }
}
