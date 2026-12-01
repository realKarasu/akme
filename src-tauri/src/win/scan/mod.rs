//! The Windows side of the Virus scan page: Microsoft Defender, signatures, the saved key and the
//! Open dialog. The parsing behind them is in `crate::scan`.

pub mod dialog;
pub mod key;
pub mod trust;

use crate::scan::defender::{self, DefenderResult};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// A file scan takes seconds; a huge archive can take minutes.
const DEFENDER_TIMEOUT: Duration = Duration::from_secs(10 * 60);

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Whether Defender's antivirus service runs. When another antivirus is active it is stopped, and
/// MpCmdRun then exits without a word. None when Windows does not say.
fn defender_running() -> Option<bool> {
    use windows::core::w;
    use windows::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
        SERVICE_STATUS,
    };
    unsafe {
        let scm = OpenSCManagerW(None, None, SC_MANAGER_CONNECT).ok()?;
        let running = OpenServiceW(scm, w!("WinDefend"), SERVICE_QUERY_STATUS).ok().and_then(|svc| {
            let mut status = SERVICE_STATUS::default();
            let state = QueryServiceStatus(svc, &mut status).ok().map(|_| status.dwCurrentState == SERVICE_RUNNING);
            let _ = CloseServiceHandle(svc);
            state
        });
        let _ = CloseServiceHandle(scm);
        running
    }
}

/// Scans one file with Microsoft Defender, without cleaning or moving anything. Blocks.
pub fn defender_scan(path: &Path) -> DefenderResult {
    if defender_running() == Some(false) {
        return defender::not_active();
    }
    let program_files = env_dir("ProgramW6432").or_else(|| env_dir("ProgramFiles"));
    let Some(exe) = defender::find(env_dir("ProgramData").as_deref(), program_files.as_deref()) else {
        return DefenderResult::new("missing", Some("Microsoft Defender is not installed on this PC.".into()));
    };
    let child = Command::new(exe)
        .arg("-Scan")
        .args(["-ScanType", "3", "-File"])
        .arg(path)
        .arg("-DisableRemediation")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return DefenderResult::new("failed", Some(format!("Microsoft Defender did not start: {e}"))),
    };
    let readers: Vec<_> = [child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>), child.stderr.take().map(|s| Box::new(s) as _)]
        .into_iter()
        .flatten()
        .map(|mut r| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = r.read_to_end(&mut buf);
                buf
            })
        })
        .collect();
    let started = Instant::now();
    let exit = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) if started.elapsed() > DEFENDER_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return DefenderResult::new("failed", Some("Microsoft Defender took more than 10 minutes on this file.".into()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => return DefenderResult::new("failed", Some(format!("Microsoft Defender stopped answering: {e}"))),
        }
    };
    let out: String = readers.into_iter().filter_map(|t| t.join().ok()).map(|b| defender::decode(&b)).collect::<Vec<_>>().join("\n");
    defender::parse(exit, &out)
}

/// Opens a web page in the default browser.
pub fn open_url(url: &str) -> Result<(), String> {
    use windows::core::{w, HSTRING};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    if !url.starts_with("https://") {
        return Err("Akmē only opens https links.".into());
    }
    let done = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
    if done.0 as isize > 32 {
        Ok(())
    } else {
        Err("Windows could not open the browser.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Scans a copy of Notepad in a temporary folder. A harmless file: never a test virus.
    #[test]
    fn defender_on_a_copy_of_notepad() {
        let windir = env_dir("WINDIR").unwrap_or_else(|| r"C:\Windows".into());
        let notepad = windir.join(r"System32\notepad.exe");
        if !notepad.is_file() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("akme-scan-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let copy = dir.join("notepad copy.exe");
        std::fs::copy(&notepad, &copy).unwrap();
        let r = defender_scan(&copy);
        let _ = std::fs::remove_dir_all(&dir);
        // On a PC with another antivirus Defender cannot scan; anything else must be clean.
        assert!(["clean", "notActive", "missing"].contains(&r.state.as_str()), "{r:?}");
    }
}
