//! Everything that talks to Windows.

pub mod adl;
pub mod autoclick;
pub mod borderless;
pub mod checkup;
pub mod cleaner;
pub mod credential;
pub mod cursor;
pub mod cursor_pack;
pub mod debloat;
pub mod diskmap;
pub mod display;
pub mod fans;
pub mod fps;
pub mod games;
pub mod gpu;
pub mod hardware;
pub mod hooks;
pub mod library;
pub mod mag;
pub mod nvapi;
pub mod optimizer;
pub mod potato;
pub mod procs;
pub mod scan;
pub mod shortcut;
pub mod shredder;
pub mod sysmon;
pub mod uninstall;
pub mod vib;
pub mod window;

use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "Akme";

/// Start with Windows. Running as administrator, through a scheduled task at logon with the
/// highest rights, so Windows starts Akmē elevated without asking. Otherwise through the
/// per-user Run key.
pub fn set_autostart(on: bool) -> Result<(), String> {
    if on {
        if hardware::is_admin() && create_task().is_ok() {
            return delete_run_value();
        }
        if task_exists() {
            return Ok(());
        }
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY).map_err(|e| e.to_string())?;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        key.set_value(RUN_NAME, &format!("\"{}\" --autostart", exe.display())).map_err(|e| e.to_string())
    } else {
        delete_run_value()?;
        if task_exists() && !schtasks(&["/delete", "/tn", TASK_NAME, "/f"]) {
            return Err("Start Akmē as administrator to turn this off.".into());
        }
        Ok(())
    }
}

/// An entry in the Run key moves to the scheduled task once Akmē runs as administrator.
pub fn upgrade_autostart() {
    if hardware::is_admin() && run_value_exists() && create_task().is_ok() {
        let _ = delete_run_value();
    }
}

const TASK_NAME: &str = "Akme";

fn delete_run_value() -> Result<(), String> {
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN_KEY, winreg::enums::KEY_ALL_ACCESS) else {
        return Ok(());
    };
    match key.delete_value(RUN_NAME) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

fn run_value_exists() -> bool {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY).and_then(|k| k.get_value::<String, _>(RUN_NAME)).is_ok()
}

/// The task scheduler lists its tasks here, readable without administrator.
fn task_exists() -> bool {
    RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey(format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\TaskCache\Tree\{TASK_NAME}"))
        .is_ok()
}

fn schtasks(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("schtasks.exe")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The task's definition: at this user's logon, highest rights, no time limit, battery or not.
fn task_xml(user: &str, exe: &str) -> String {
    let user = xml_escape(user);
    let exe = xml_escape(exe);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts Akmē at logon.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>--autostart</Arguments></Exec></Actions>
</Task>
"#
    )
}

fn create_task() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let user = match (std::env::var("USERDOMAIN"), std::env::var("USERNAME")) {
        (Ok(d), Ok(u)) if !d.is_empty() && !u.is_empty() => format!(r"{d}\{u}"),
        _ => return Err("Unknown user.".into()),
    };
    let xml = task_xml(&user, &exe.display().to_string());
    // schtasks reads the definition as UTF-16 with its byte order mark.
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
    let path = std::env::temp_dir().join(format!("akme-task-{}.xml", std::process::id()));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    let ok = schtasks(&["/create", "/tn", TASK_NAME, "/xml", &path.to_string_lossy(), "/f"]);
    let _ = std::fs::remove_file(&path);
    if ok {
        Ok(())
    } else {
        Err("The task scheduler refused the start entry.".into())
    }
}

/// Luna, the app's name before Akmē: drops its Run entry and says whether it was there.
pub fn forget_luna_autostart() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, winreg::enums::KEY_ALL_ACCESS)
        .and_then(|k| k.delete_value("Luna"))
        .is_ok()
}

/// Removes the old Luna install (its shortcuts and its entry in the app list) with its own
/// uninstaller, in the background. Settings live elsewhere and were copied before.
pub fn remove_luna_install() {
    let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) else { return };
    let dir = std::path::PathBuf::from(local).join("Luna");
    let uninstaller = dir.join("uninstall.exe");
    let ours = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf()));
    if !uninstaller.exists() || ours.as_deref() == Some(dir.as_path()) {
        return;
    }
    let _ = std::process::Command::new(uninstaller).arg("/S").spawn();
}

pub fn autostart_enabled() -> bool {
    run_value_exists() || task_exists()
}

/// Whether this copy of Akmē runs as administrator.
pub fn is_admin() -> bool {
    hardware::is_admin()
}

/// Another copy of Akmē is already open (the single-instance plugin's window, see its source).
pub fn already_running(identifier: &str) -> bool {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    let class = HSTRING::from(format!("{identifier}-sic"));
    let title = HSTRING::from(format!("{identifier}-siw"));
    unsafe { FindWindowW(&class, &title).is_ok_and(|h| !h.is_invalid()) }
}

/// Opens a folder in Explorer.
pub fn open_dir(dir: &std::path::Path) {
    let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
}

/// Something the user should know about this system, shown in the app.
pub fn note() -> Option<String> {
    None
}

/// Starts Akmē again as administrator (Windows asks first), on `page` when it is not empty.
/// The caller then quits this copy.
pub fn relaunch_admin(page: &str) -> Result<(), String> {
    use windows::core::{w, HSTRING};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut args = format!("--after {}", std::process::id());
    if !page.is_empty() && page.chars().all(|c| c.is_ascii_alphanumeric()) {
        args.push_str(&format!(" --page {page}"));
    }
    if std::env::args().any(|a| a == "--autostart") {
        args.push_str(" --autostart");
    }
    let args = HSTRING::from(args);
    let done = unsafe { ShellExecuteW(None, w!("runas"), &HSTRING::from(exe.as_os_str()), &args, None, SW_SHOWNORMAL) };
    // Anything above 32 means it started. Five is a refused prompt.
    match done.0 as isize {
        n if n > 32 => Ok(()),
        5 => Err("Windows did not get permission to start Akmē as administrator.".into()),
        n => Err(format!("Akmē could not start as administrator (error {n}).")),
    }
}

/// Waits a few seconds for the copy of Akmē that started this one to close.
pub fn wait_for_exit(pid: u32) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let _ = WaitForSingleObject(h, 5000);
            let _ = CloseHandle(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_runs_elevated_at_this_users_logon() {
        let xml = task_xml(r"PC\A&B", r"C:\Users\A&B\Akmē\akme.exe");
        assert!(xml.contains(r"<UserId>PC\A&amp;B</UserId></LogonTrigger>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(xml.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
        assert!(xml.contains(r"<Command>C:\Users\A&amp;B\Akmē\akme.exe</Command><Arguments>--autostart</Arguments>"));
    }
}
