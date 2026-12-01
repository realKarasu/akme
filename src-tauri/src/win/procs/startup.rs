//! What starts with Windows, read only: the Run keys, the Startup folders and the scheduled
//! tasks that run at logon or boot. Windows' own tasks under \Microsoft are left out.

use crate::checkup::parse::approved;
use crate::taskman::{cmdline, StartupEntry, Trust};
use std::path::{Path, PathBuf};
use windows::core::{Interface, BSTR, HSTRING};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
use windows::Win32::System::TaskScheduler::{
    IExecAction, ITaskFolder, ITaskService, TaskScheduler, TASK_ACTION_EXEC, TASK_ENUM_HIDDEN, TASK_TRIGGER_BOOT, TASK_TRIGGER_LOGON,
    TASK_TRIGGER_TYPE2,
};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

/// One raw entry before its file is checked.
pub struct Raw {
    pub name: String,
    pub source: &'static str,
    pub command: String,
    pub path: Option<String>,
    pub enabled: bool,
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn is_enabled(root: &RegKey, sub: &str, name: &str) -> bool {
    root.open_subkey(format!(r"{APPROVED}\{sub}")).and_then(|k| k.get_raw_value(name)).map(|v| approved(&v.bytes)).unwrap_or(true)
}

fn run_keys(out: &mut Vec<Raw>) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for (root, key, approved_in, source) in [
        (&hkcu, RUN, "Run", "Registry, this user"),
        (&hklm, RUN, "Run", "Registry, all users"),
        (&hklm, RUN32, "Run32", "Registry, all users (32-bit)"),
    ] {
        let Ok(k) = root.open_subkey(key) else { continue };
        for (name, _) in k.enum_values().flatten() {
            let Ok(command) = k.get_value::<String, _>(&name) else { continue };
            if command.trim().is_empty() {
                continue;
            }
            let path = cmdline::exe_of(&command, env).map(|p| resolve(&p));
            out.push(Raw { enabled: is_enabled(root, approved_in, &name), name, source, command, path });
        }
    }
}

/// A bare file name such as "rundll32.exe" is looked up in System32.
fn resolve(p: &str) -> String {
    if p.contains('\\') {
        return p.to_string();
    }
    let sys = env("SystemRoot").map(|r| PathBuf::from(r).join("System32").join(p));
    match sys {
        Some(s) if s.exists() => s.to_string_lossy().into_owned(),
        _ => p.to_string(),
    }
}

fn link_target(link: &Path) -> Option<String> {
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        shell.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(link.as_os_str()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        shell.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..n]);
        (!s.is_empty()).then(|| cmdline::expand(&s, env))
    }
}

fn folders(out: &mut Vec<Raw>) {
    let user = env("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\Startup"));
    let all = env("ProgramData").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\StartUp"));
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for (dir, root, source) in [(user, &hkcu, "Startup folder, this user"), (all, &hklm, "Startup folder, all users")] {
        let Some(dir) = dir else { continue };
        let Ok(items) = std::fs::read_dir(&dir) else { continue };
        for item in items.flatten() {
            let file = item.file_name().to_string_lossy().into_owned();
            if file.eq_ignore_ascii_case("desktop.ini") || !item.path().is_file() {
                continue;
            }
            let full = item.path();
            let is_link = full.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
            let path = if is_link { link_target(&full) } else { Some(full.to_string_lossy().into_owned()) };
            let name = full.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or(file.clone());
            out.push(Raw {
                enabled: is_enabled(root, "StartupFolder", &file),
                name,
                source,
                command: path.clone().unwrap_or_else(|| full.to_string_lossy().into_owned()),
                path,
            });
        }
    }
}

fn var_i4(n: i32) -> VARIANT {
    let mut v = VARIANT::default();
    unsafe {
        let inner = &mut *v.Anonymous.Anonymous;
        inner.vt = VT_I4;
        inner.Anonymous.lVal = n;
    }
    v
}

fn tasks(out: &mut Vec<Raw>) {
    unsafe {
        let Ok(service) = CoCreateInstance::<_, ITaskService>(&TaskScheduler, None, CLSCTX_INPROC_SERVER) else { return };
        let none = VARIANT::default();
        if service.Connect(&none, &none, &none, &none).is_err() {
            return;
        }
        let Ok(root) = service.GetFolder(&BSTR::from("\\")) else { return };
        walk(&root, out, 0);
    }
}

unsafe fn walk(folder: &ITaskFolder, out: &mut Vec<Raw>, depth: u32) {
    if depth > 6 {
        return;
    }
    if let Ok(list) = folder.GetTasks(TASK_ENUM_HIDDEN.0) {
        for i in 1..=list.Count().unwrap_or(0) {
            let Ok(task) = list.get_Item(&var_i4(i)) else { continue };
            let Ok(def) = task.Definition() else { continue };
            let Ok(triggers) = def.Triggers() else { continue };
            let mut count = 0;
            let _ = triggers.Count(&mut count);
            let at_start = (1..=count).any(|t| {
                let mut kind = TASK_TRIGGER_TYPE2::default();
                triggers.get_Item(t).and_then(|tr| tr.Type(&mut kind)).is_ok() && (kind == TASK_TRIGGER_LOGON || kind == TASK_TRIGGER_BOOT)
            });
            if !at_start {
                continue;
            }
            let Ok(actions) = def.Actions() else { continue };
            let mut n = 0;
            let _ = actions.Count(&mut n);
            for a in 1..=n {
                let Ok(action) = actions.get_Item(a) else { continue };
                let mut kind = Default::default();
                if action.Type(&mut kind).is_err() || kind != TASK_ACTION_EXEC {
                    continue;
                }
                let Ok(exec) = action.cast::<IExecAction>() else { continue };
                let (mut p, mut args) = (BSTR::new(), BSTR::new());
                let _ = exec.Path(&mut p);
                let _ = exec.Arguments(&mut args);
                let exe = cmdline::expand(p.to_string().trim().trim_matches('"'), env);
                if exe.is_empty() {
                    continue;
                }
                let command = if args.is_empty() { exe.clone() } else { format!("{exe} {args}") };
                out.push(Raw {
                    name: task.Name().map(|n| n.to_string()).unwrap_or_default(),
                    source: "Scheduled task at sign-in",
                    command,
                    path: Some(resolve(&exe)),
                    enabled: task.Enabled().map(|b| b.as_bool()).unwrap_or(true),
                });
            }
        }
    }
    if let Ok(subs) = folder.GetFolders(0) {
        for i in 1..=subs.Count().unwrap_or(0) {
            let Ok(sub) = subs.get_Item(&var_i4(i)) else { continue };
            // Windows' own tasks: hundreds of them, all signed by Microsoft.
            if sub.Path().map(|p| p.to_string().to_lowercase().starts_with(r"\microsoft")).unwrap_or(false) {
                continue;
            }
            walk(&sub, out, depth + 1);
        }
    }
}

/// Every entry, unchecked. Needs COM on this thread.
pub fn raw() -> Vec<Raw> {
    let mut out = Vec::new();
    run_keys(&mut out);
    folders(&mut out);
    tasks(&mut out);
    out
}

/// Files that start with Windows and are turned on, in lower case.
pub fn autostart_paths(list: &[Raw]) -> Vec<String> {
    list.iter().filter(|r| r.enabled).filter_map(|r| r.path.as_ref().map(|p| p.to_lowercase())).collect()
}

pub fn entries(list: Vec<Raw>, judge: impl Fn(&str, bool) -> Trust) -> Vec<StartupEntry> {
    let mut out: Vec<StartupEntry> = list
        .into_iter()
        .map(|r| {
            let trust = match &r.path {
                Some(p) if Path::new(p).is_file() => judge(p, r.enabled),
                _ => Trust {
                    level: crate::taskman::TrustLevel::Check,
                    signer: None,
                    reasons: vec!["The file it starts was not found.".into()],
                },
            };
            StartupEntry { name: r.name, source: r.source.into(), command: r.command, path: r.path, enabled: r.enabled, trust }
        })
        .collect();
    out.sort_by_key(|e| (!e.enabled, e.name.to_lowercase()));
    out
}
