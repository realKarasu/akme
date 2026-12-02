//! The Uninstaller page on Windows: installed programs from the registry and the Microsoft
//! Store, their own uninstaller, then a conservative look for what they left behind.
//! The matching rules live in `crate::uninstall`, where they are tested.

use crate::sweep::{measure, Spot};
use crate::uninstall::{
    container_only_holds, family_name, install_date, matches_name, name_keys, publisher_keys, registry_path_ok, safe_below, split_command,
    strictly_under, valid_package, Leftover, Program, ProgramList, RemoveResult, UninstallOutcome, UninstallProgress, UNINSTALL_KEY,
};
use serde::Deserialize;
use std::collections::HashSet;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicAccountingInformation, QueryInformationJobObject,
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

/// No uninstaller is waited for longer than this.
const LONGEST_WAIT: Duration = Duration::from_secs(2 * 60 * 60);

// ---------------- the registry list ----------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hive {
    Machine64,
    Machine32,
    User,
}

impl Hive {
    const ALL: [Hive; 3] = [Hive::Machine64, Hive::Machine32, Hive::User];

    fn tag(self) -> &'static str {
        match self {
            Hive::Machine64 => "hklm64",
            Hive::Machine32 => "hklm32",
            Hive::User => "hkcu",
        }
    }

    fn root(self) -> RegKey {
        RegKey::predef(if self == Hive::User { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE })
    }

    /// The Uninstall key, without the hive.
    fn list_path(self) -> String {
        match self {
            Hive::Machine32 => UNINSTALL_KEY.replacen("SOFTWARE", r"SOFTWARE\WOW6432Node", 1),
            _ => UNINSTALL_KEY.to_string(),
        }
    }

    fn prefix(self) -> &'static str {
        if self == Hive::User {
            "HKCU"
        } else {
            "HKLM"
        }
    }
}

/// One entry of the Uninstall keys, as Settings > Apps would show it.
#[derive(Clone)]
pub struct Entry {
    hive: Hive,
    key: String,
    pub name: String,
    publisher: String,
    version: String,
    date: Option<String>,
    size: u64,
    location: String,
    icon: String,
    uninstall: String,
    quiet_uninstall: String,
}

impl Entry {
    fn id(&self) -> String {
        format!("{}|{}", self.hive.tag(), self.key)
    }

    /// "HKLM\SOFTWARE\...\Uninstall\<key>".
    fn reg_path(&self) -> String {
        format!(r"{}\{}\{}", self.hive.prefix(), self.hive.list_path(), self.key)
    }

    fn still_listed(&self) -> bool {
        self.hive.root().open_subkey(format!(r"{}\{}", self.hive.list_path(), self.key)).is_ok()
    }
}

/// Every program in the Uninstall keys. Windows parts, updates and the pieces of a bigger
/// program (ParentKeyName) are left out, and so are entries with no name.
pub fn registry_entries() -> Vec<Entry> {
    let mut out = Vec::new();
    for hive in Hive::ALL {
        let Ok(list) = hive.root().open_subkey(hive.list_path()) else { continue };
        for sub in list.enum_keys().flatten() {
            let Ok(k) = list.open_subkey(&sub) else { continue };
            let Ok(name) = k.get_value::<String, _>("DisplayName") else { continue };
            if name.trim().is_empty()
                || k.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1
                || k.get_value::<String, _>("ParentKeyName").is_ok()
                || k.get_value::<String, _>("ReleaseType").is_ok_and(|t| t.contains("Update") || t == "Hotfix")
            {
                continue;
            }
            let text = |v: &str| k.get_value::<String, _>(v).map(|s| s.trim().to_string()).unwrap_or_default();
            out.push(Entry {
                hive,
                key: sub,
                name: name.trim().to_string(),
                publisher: text("Publisher"),
                version: text("DisplayVersion"),
                date: install_date(&text("InstallDate")),
                size: k.get_value::<u32, _>("EstimatedSize").map(|kb| kb as u64 * 1024).unwrap_or(0),
                location: text("InstallLocation").trim_matches('"').trim_end_matches('\\').to_string(),
                icon: text("DisplayIcon"),
                uninstall: text("UninstallString"),
                quiet_uninstall: text("QuietUninstallString"),
            });
        }
    }
    out
}

fn find_entry(id: &str) -> Option<Entry> {
    registry_entries().into_iter().find(|e| e.id() == id)
}

fn admin() -> bool {
    super::procs::admin()
}

// ---------------- Store apps ----------------

use super::debloat::powershell;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StoreRow {
    full: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    display: Option<String>,
    #[serde(default)]
    publisher: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    location: Option<String>,
    #[serde(default)]
    date: Option<String>,
    #[serde(default)]
    logo: Option<String>,
}

/// Store apps of this account. Frameworks, Windows parts and apps Windows will not remove are
/// left out. The friendly name comes from the app's manifest when it is written there plainly.
const STORE_SCRIPT: &str = r#"$ErrorActionPreference='SilentlyContinue'; $ProgressPreference='SilentlyContinue'
$rows = foreach ($p in Get-AppxPackage) {
  if ($p.IsFramework -or $p.IsResourcePackage -or $p.NonRemovable -or "$($p.SignatureKind)" -eq 'System') { continue }
  $display = $null; $pub = $null; $logo = $null; $date = $null
  try {
    [xml]$m = Get-Content -LiteralPath (Join-Path $p.InstallLocation 'AppxManifest.xml') -Raw
    $display = $m.Package.Properties.DisplayName; $pub = $m.Package.Properties.PublisherDisplayName; $logo = $m.Package.Properties.Logo
  } catch {}
  try { $date = (Get-Item -LiteralPath $p.InstallLocation).CreationTime.ToString('yyyy-MM-dd') } catch {}
  [pscustomobject]@{ Full = $p.PackageFullName; Name = $p.Name; Display = $display; Publisher = $pub; Version = "$($p.Version)"; Location = $p.InstallLocation; Date = $date; Logo = $logo }
}
ConvertTo-Json -InputObject @($rows) -Compress"#;

fn plain(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.starts_with("ms-resource:"))
}

/// "Microsoft.WindowsCalculator" gives "Windows Calculator" when the manifest has no plain name.
fn readable(package: &str) -> String {
    let last = package.rsplit('.').next().unwrap_or(package);
    let mut out = String::new();
    for (i, c) in last.chars().enumerate() {
        if i > 0 && c.is_uppercase() && !out.ends_with(' ') {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

fn store_apps() -> Result<Vec<Program>, String> {
    let text = powershell(STORE_SCRIPT)?;
    let rows: Vec<StoreRow> = serde_json::from_str(text.trim()).map_err(|e| format!("The list of Store apps could not be read: {e}"))?;
    Ok(rows
        .into_iter()
        .filter(|r| valid_package(&r.full))
        .map(|r| {
            let name = plain(r.display).unwrap_or_else(|| readable(&r.name));
            Program {
                id: format!("appx|{}", r.full),
                name,
                publisher: plain(r.publisher).unwrap_or_default(),
                version: r.version.unwrap_or_default(),
                install_date: r.date,
                size: 0,
                location: r.location.unwrap_or_default(),
                icon: r.logo.unwrap_or_default(),
                source: "store".into(),
                scope: "user".into(),
                has_uninstaller: true,
                quiet: true,
                needs_admin: false,
            }
        })
        .collect())
}

/// Every program the page can remove: classic programs first, then Store apps.
pub fn list() -> ProgramList {
    let store = std::thread::spawn(store_apps);
    let admin = admin();
    let mut seen = HashSet::new();
    let mut programs: Vec<Program> = Vec::new();
    let mut entries = registry_entries();
    // The same program in two keys: keep the one that can uninstall itself.
    entries.sort_by_key(|e| e.uninstall.is_empty());
    for e in entries {
        if !seen.insert((e.name.to_lowercase(), e.version.to_lowercase())) {
            continue;
        }
        let machine = e.hive != Hive::User;
        programs.push(Program {
            id: e.id(),
            name: e.name.clone(),
            publisher: e.publisher.clone(),
            version: e.version.clone(),
            install_date: e.date.clone(),
            size: e.size,
            location: e.location.clone(),
            icon: e.icon.clone(),
            source: "program".into(),
            scope: if machine { "machine" } else { "user" }.into(),
            has_uninstaller: !e.uninstall.is_empty(),
            quiet: !e.quiet_uninstall.is_empty(),
            needs_admin: machine && !admin,
        });
    }
    let mut store_error = None;
    match store.join().unwrap_or_else(|_| Err("The list of Store apps could not be read.".into())) {
        Ok(apps) => programs.extend(apps),
        Err(e) => store_error = Some(e),
    }
    programs.sort_by_key(|p| p.name.to_lowercase());
    ProgramList { programs, admin, store_error }
}

// ---------------- running an uninstaller ----------------

struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Helpers some uninstallers start from the temp folder before they close themselves:
/// NSIS ("Au_.exe") and Inno Setup ("_iu*.tmp").
fn helper_running() -> bool {
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let snap = Owned(snap);
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap.0, &mut entry).is_ok();
        while ok {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
            if name == "au_.exe" || (name.starts_with("_iu") && name.ends_with(".tmp")) {
                return true;
            }
            ok = Process32NextW(snap.0, &mut entry).is_ok();
        }
    }
    false
}

fn wait_for_helpers(started: Instant) {
    while helper_running() && started.elapsed() < LONGEST_WAIT {
        std::thread::sleep(Duration::from_millis(700));
    }
}

/// Starts the uninstaller and waits until it and everything it started have closed.
fn run_uninstaller(command: &str) -> Result<Option<i32>, String> {
    let (exe, args) = split_command(command).ok_or("The uninstall command of this program could not be read.")?;
    let exe = if exe == "msiexec.exe" {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        Path::new(&root).join(r"System32\msiexec.exe")
    } else {
        PathBuf::from(exe)
    };
    if exe.is_absolute() && !exe.exists() {
        return Err(format!("The uninstaller is missing ({}). Use Force remove to look for what is left.", exe.display()));
    }
    let started = Instant::now();
    let mut cmd = std::process::Command::new(&exe);
    if !args.is_empty() {
        cmd.raw_arg(&args);
    }
    if let Some(dir) = exe.parent().filter(|d| d.is_dir()) {
        cmd.current_dir(dir);
    }
    match cmd.spawn() {
        Ok(mut child) => {
            // A job holds the uninstaller and every process it starts, so a copy it runs from
            // the temp folder is waited for too.
            let job = unsafe { CreateJobObjectW(None, &HSTRING::new()) }.ok().map(Owned);
            if let Some(job) = &job {
                let process = HANDLE(child.as_raw_handle());
                let _ = unsafe { AssignProcessToJobObject(job.0, process) };
            }
            let status = child.wait().map_err(|e| e.to_string())?;
            if let Some(job) = &job {
                while started.elapsed() < LONGEST_WAIT {
                    let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
                    let asked = unsafe {
                        QueryInformationJobObject(
                            Some(job.0),
                            JobObjectBasicAccountingInformation,
                            &mut info as *mut _ as *mut _,
                            std::mem::size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                            None,
                        )
                    };
                    if asked.is_err() || info.ActiveProcesses == 0 {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
            wait_for_helpers(started);
            Ok(status.code())
        }
        // The uninstaller asks for administrator: Windows shows its prompt.
        Err(e) if e.raw_os_error() == Some(740) => {
            let code = run_elevated(&exe, &args)?;
            wait_for_helpers(started);
            Ok(code)
        }
        Err(e) => Err(format!("The uninstaller did not start: {e}")),
    }
}

fn run_elevated(exe: &Path, args: &str) -> Result<Option<i32>, String> {
    let file = HSTRING::from(exe.as_os_str());
    let params = HSTRING::from(args);
    let dir = HSTRING::from(exe.parent().map(|d| d.as_os_str().to_owned()).unwrap_or_default());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: windows::core::PCWSTR(file.as_ptr()),
        lpParameters: windows::core::PCWSTR(params.as_ptr()),
        lpDirectory: windows::core::PCWSTR(dir.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info) }.map_err(|_| "Windows did not get permission to run the uninstaller.".to_string())?;
    if info.hProcess.is_invalid() {
        return Ok(None);
    }
    let process = Owned(info.hProcess);
    let mut code = 0u32;
    unsafe {
        if WaitForSingleObject(process.0, LONGEST_WAIT.as_millis() as u32) != WAIT_OBJECT_0 {
            return Ok(None);
        }
        let _ = GetExitCodeProcess(process.0, &mut code);
    }
    Ok(Some(code as i32))
}

// ---------------- leftovers ----------------

/// The last leftovers found. Only these can be deleted, so the page can never name a path of
/// its own.
static FOUND: LazyLock<Mutex<Vec<Leftover>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute() && p.components().count() >= 2)
}

struct Roots {
    /// Folders looked through for programs' folders.
    search: Vec<PathBuf>,
    /// Folders that need administrator to change.
    machine: Vec<PathBuf>,
    /// Start menu folders, for shortcuts.
    menus: Vec<PathBuf>,
    /// %LOCALAPPDATA%\Packages, for Store apps.
    packages: Option<PathBuf>,
}

impl Roots {
    fn new() -> Roots {
        let pf = env_dir("ProgramFiles");
        let pf86 = env_dir("ProgramFiles(x86)");
        let data = env_dir("ProgramData");
        let roaming = env_dir("APPDATA");
        let local = env_dir("LOCALAPPDATA");
        let menu = |base: &Option<PathBuf>| base.as_ref().map(|b| b.join(r"Microsoft\Windows\Start Menu\Programs"));
        let mut search: Vec<PathBuf> = [&pf, &pf86, &data, &roaming, &local].into_iter().flatten().cloned().collect();
        if let Some(l) = &local {
            search.push(l.join("Programs"));
        }
        search.dedup();
        Roots {
            search,
            machine: [pf, pf86.clone(), data.clone()].into_iter().flatten().collect(),
            menus: [menu(&roaming), menu(&data)].into_iter().flatten().collect(),
            packages: local.map(|l| l.join("Packages")),
        }
    }

    /// Every folder a leftover may sit in.
    fn all(&self) -> Vec<String> {
        self.search.iter().chain(&self.menus).chain(&self.packages).map(|p| p.display().to_string()).collect()
    }

    fn machine_wide(&self, path: &Path) -> bool {
        let roots: Vec<String> = self.machine.iter().map(|p| p.display().to_string()).collect();
        strictly_under(&path.display().to_string(), &roots)
    }
}

fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).map(|m| m.file_type().is_symlink()).unwrap_or(true)
}

/// A folder or file Akmē may offer and delete: strictly inside a known folder, never inside a
/// protected one, never a link, never Akmē's own folder.
fn path_ok(path: &Path, roots: &Roots) -> bool {
    let all = roots.all();
    let text = path.display().to_string();
    if !strictly_under(&text, &all) || !safe_below(&text, &all) || is_link(path) {
        return false;
    }
    let ours = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    !ours.is_some_and(|o| o.starts_with(path) || path.starts_with(&o))
}

fn children(dir: &Path) -> Vec<(String, PathBuf, bool)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|e| {
            let ft = e.file_type().ok()?;
            (!ft.is_symlink()).then(|| (e.file_name().to_string_lossy().into_owned(), e.path(), ft.is_dir()))
        })
        .collect()
}

/// `path` is `outer` or sits inside it, compared without case like Windows does.
fn within(path: &str, outer: &str) -> bool {
    let p = path.trim_end_matches('\\').to_lowercase();
    let o = outer.trim_end_matches('\\').to_lowercase();
    p == o || p.strip_prefix(&o).is_some_and(|rest| rest.starts_with('\\'))
}

/// A shortcut is matched on its name without ".lnk".
fn stem(name: &str) -> &str {
    name.strip_suffix(".lnk").or_else(|| name.strip_suffix(".LNK")).or_else(|| name.strip_suffix(".url")).unwrap_or(name)
}

struct Finder<'a> {
    roots: &'a Roots,
    keys: Vec<String>,
    publishers: Vec<String>,
    /// Install folders of every other program: nothing inside or around them is offered.
    others: Vec<String>,
    admin: bool,
    out: Vec<Leftover>,
}

impl Finder<'_> {
    fn shared(&self, path: &Path) -> bool {
        let p = path.display().to_string();
        self.others.iter().any(|o| within(o, &p) || within(&p, o))
    }

    fn add_path(&mut self, kind: &str, path: &Path, reason: &str) {
        if !path_ok(path, self.roots) || self.shared(path) {
            return;
        }
        let text = path.display().to_string();
        // Keep the outer folder only: skip one already covered, drop the ones this one covers.
        if self.out.iter().any(|l| l.kind != "registry" && within(&text, &l.path)) {
            return;
        }
        self.out.retain(|l| l.kind == "registry" || !within(&l.path, &text));
        let bytes =
            if path.is_dir() { measure(&[Spot::all(path.to_path_buf())]).0 } else { std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) };
        self.out.push(Leftover {
            id: format!("{kind}:{text}"),
            kind: kind.into(),
            path: text,
            bytes,
            needs_admin: self.roots.machine_wide(path) && !self.admin,
            reason: reason.into(),
        });
    }

    /// Folders named after the program, or after its publisher when they hold nothing else.
    fn folders(&mut self, base: &Path, kind: &str, files_too: bool) {
        for (name, path, dir) in children(base) {
            if !dir && !files_too {
                continue;
            }
            let label = if dir { name.as_str() } else { stem(&name) };
            if matches_name(label, &self.keys) {
                self.add_path(kind, &path, if dir { "Named after the program" } else { "Shortcut to the program" });
            } else if dir && self.publishers.contains(&crate::uninstall::normalize(&name)) {
                let inside = children(&path);
                let names: Vec<String> = inside.iter().map(|(n, _, d)| if *d { n.clone() } else { stem(n).to_string() }).collect();
                if container_only_holds(&names, &self.keys) {
                    self.add_path(kind, &path, "Publisher folder with nothing else in it");
                } else {
                    for ((_, p, d), label) in inside.iter().zip(&names) {
                        if (*d || files_too) && matches_name(label, &self.keys) {
                            self.add_path(kind, p, "Named after the program, in the publisher folder");
                        }
                    }
                }
            }
        }
    }

    fn registry(&mut self) {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        for (root, prefix, base) in [(&hkcu, "HKCU", "SOFTWARE"), (&hklm, "HKLM", "SOFTWARE"), (&hklm, "HKLM", r"SOFTWARE\WOW6432Node")] {
            let Ok(soft) = root.open_subkey(base) else { continue };
            for name in soft.enum_keys().flatten() {
                if matches_name(&name, &self.keys) {
                    self.add_key(prefix, &format!(r"{base}\{name}"), "Named after the program");
                } else if self.publishers.contains(&crate::uninstall::normalize(&name)) {
                    let Ok(publisher) = soft.open_subkey(&name) else { continue };
                    let subs: Vec<String> = publisher.enum_keys().flatten().collect();
                    let has_values = publisher.enum_values().next().is_some();
                    if !has_values && container_only_holds(&subs, &self.keys) {
                        self.add_key(prefix, &format!(r"{base}\{name}"), "Publisher key with nothing else in it");
                    } else {
                        let hits: Vec<&String> = subs.iter().filter(|s| matches_name(s, &self.keys)).collect();
                        for sub in hits {
                            self.add_key(prefix, &format!(r"{base}\{name}\{sub}"), "Named after the program, under the publisher key");
                        }
                    }
                }
            }
        }
    }

    fn add_key(&mut self, prefix: &str, path: &str, reason: &str) {
        let full = format!(r"{prefix}\{path}");
        if !registry_path_ok(&full) || self.out.iter().any(|l| l.path.eq_ignore_ascii_case(&full)) {
            return;
        }
        self.out.push(Leftover {
            id: format!("registry:{full}"),
            kind: "registry".into(),
            path: full,
            bytes: 0,
            needs_admin: prefix == "HKLM" && !self.admin,
            reason: reason.into(),
        });
    }
}

fn other_locations(skip_id: &str) -> Vec<String> {
    registry_entries()
        .into_iter()
        .filter(|e| e.id() != skip_id && !e.location.is_empty())
        .map(|e| e.location.to_lowercase().trim_end_matches('\\').to_string())
        .filter(|l| l.len() > 3)
        .collect()
}

fn scan_program(entry: &Entry) -> Vec<Leftover> {
    let roots = Roots::new();
    let mut f = Finder {
        roots: &roots,
        keys: name_keys(&entry.name, &entry.publisher),
        publishers: publisher_keys(&entry.publisher),
        others: other_locations(&entry.id()),
        admin: admin(),
        out: Vec::new(),
    };
    if !entry.location.is_empty() {
        let loc = PathBuf::from(&entry.location);
        let folder = loc.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let named = matches_name(&folder, &f.keys) || f.publishers.contains(&crate::uninstall::normalize(&folder));
        if loc.is_dir() && named {
            f.add_path("folder", &loc, "Install folder of the program");
        }
    }
    for base in roots.search.clone() {
        f.folders(&base, "folder", false);
    }
    for base in roots.menus.clone() {
        f.folders(&base, "shortcut", true);
    }
    f.registry();
    if entry.still_listed() {
        let path = entry.reg_path();
        if registry_path_ok(&path) {
            f.out.push(Leftover {
                id: format!("registry:{path}"),
                kind: "registry".into(),
                needs_admin: entry.hive != Hive::User && !f.admin,
                path,
                bytes: 0,
                reason: "Its line in the list of installed programs".into(),
            });
        }
    }
    f.out
}

fn scan_store(full: &str) -> Vec<Leftover> {
    let roots = Roots::new();
    let mut f = Finder { roots: &roots, keys: Vec::new(), publishers: Vec::new(), others: Vec::new(), admin: admin(), out: Vec::new() };
    if let (Some(family), Some(packages)) = (family_name(full), roots.packages.as_ref()) {
        let dir = packages.join(family);
        if dir.is_dir() {
            f.add_path("folder", &dir, "Data folder of the app");
        }
    }
    f.out
}

// ---------------- the flow ----------------

fn say(progress: &impl Fn(UninstallProgress), stage: &str, label: String) {
    progress(UninstallProgress { stage: stage.into(), label });
}

/// Uninstalls one program, then looks for what it left. With `force`, its uninstaller is
/// skipped and the look starts at once. Blocking: call it off the UI thread.
pub fn run(
    id: &str,
    restore_point: bool,
    quiet: bool,
    force: bool,
    progress: impl Fn(UninstallProgress),
) -> Result<UninstallOutcome, String> {
    let mut out = UninstallOutcome::default();
    if let Some(full) = id.strip_prefix("appx|") {
        return run_store(full, restore_point, progress);
    }
    let entry = find_entry(id).ok_or("This program is no longer in the list. Refresh the list and try again.")?;
    out.name = entry.name.clone();
    let command = if quiet && !entry.quiet_uninstall.is_empty() { &entry.quiet_uninstall } else { &entry.uninstall };
    if !force && command.is_empty() {
        return Err(format!("{} has no uninstaller of its own. Use Force remove to look for what it left.", entry.name));
    }
    if restore_point {
        say(&progress, "restore", "Making a restore point...".into());
        if let Err(e) = super::debloat::restore_point_named("Akme uninstall") {
            out.errors.push(format!("Restore point: {e}"));
        }
    }
    if !force {
        say(&progress, "uninstall", format!("Waiting for the uninstaller of {} to close...", entry.name));
        out.exit_code = run_uninstaller(command)?;
        out.ran = true;
        // Some uninstallers remove their line a moment after they close.
        let until = Instant::now() + Duration::from_secs(5);
        while entry.still_listed() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(500));
        }
        out.still_installed = entry.still_listed();
        if out.still_installed {
            // Cancelled or failed: its files are not leftovers.
            remember(Vec::new());
            return Ok(out);
        }
    }
    say(&progress, "scan", format!("Looking for what {} left behind...", entry.name));
    out.leftovers = scan_program(&entry);
    remember(out.leftovers.clone());
    Ok(out)
}

fn run_store(full: &str, restore_point: bool, progress: impl Fn(UninstallProgress)) -> Result<UninstallOutcome, String> {
    if !valid_package(full) {
        return Err("This app name could not be read.".into());
    }
    let mut out = UninstallOutcome { name: full.split('_').next().unwrap_or(full).to_string(), ..Default::default() };
    if restore_point {
        say(&progress, "restore", "Making a restore point...".into());
        if let Err(e) = super::debloat::restore_point_named("Akme uninstall") {
            out.errors.push(format!("Restore point: {e}"));
        }
    }
    say(&progress, "uninstall", "Windows is removing the app...".into());
    // The name was checked above: letters, digits and . _ - ~ only.
    let script = format!("$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; Remove-AppxPackage -Package '{full}'");
    match powershell(&script) {
        Ok(_) => out.ran = true,
        Err(e) => return Err(format!("Windows did not remove the app: {e}")),
    }
    let check = format!("if (Get-AppxPackage | Where-Object {{ $_.PackageFullName -eq '{full}' }}) {{ 'yes' }}");
    out.still_installed = powershell(&check).is_ok_and(|s| s.trim() == "yes");
    if !out.still_installed {
        say(&progress, "scan", "Looking for what the app left behind...".into());
        out.leftovers = scan_store(full);
    }
    remember(out.leftovers.clone());
    Ok(out)
}

fn remember(list: Vec<Leftover>) {
    *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = list;
}

fn delete_key(path: &str) -> Result<(), String> {
    let (hive, sub) = path.split_once('\\').ok_or("Not a registry key.")?;
    let root = match hive {
        "HKCU" => RegKey::predef(HKEY_CURRENT_USER),
        "HKLM" => RegKey::predef(HKEY_LOCAL_MACHINE),
        _ => return Err("Not a registry key Akmē may delete.".into()),
    };
    match root.delete_subkey_all(sub) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// Deletes the leftovers the page ticked. Only items of the last scan are known, and each is
/// checked again before it goes.
pub fn remove(ids: &[String]) -> RemoveResult {
    let mut res = RemoveResult::default();
    let admin = admin();
    let roots = Roots::new();
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    let mut gone = Vec::new();
    for id in ids {
        let Some(item) = found.iter().find(|l| &l.id == id) else {
            res.errors.push("An item was not in the last scan. Scan again.".into());
            continue;
        };
        if item.needs_admin && !admin {
            res.errors.push(format!("{}: needs Akmē as administrator.", item.path));
            continue;
        }
        let done = match item.kind.as_str() {
            "registry" if registry_path_ok(&item.path) => delete_key(&item.path),
            "folder" | "shortcut" => {
                let path = Path::new(&item.path);
                if !path.exists() {
                    Ok(())
                } else if !path_ok(path, &roots) {
                    Err("Akmē will not delete outside the folders it knows.".into())
                } else if path.is_dir() {
                    std::fs::remove_dir_all(path).map_err(|e| e.to_string())
                } else {
                    std::fs::remove_file(path).map_err(|e| e.to_string())
                }
            }
            _ => Err("Akmē will not delete this.".into()),
        };
        match done {
            Ok(()) => {
                res.removed += 1;
                res.freed_bytes += item.bytes;
                gone.push(id.clone());
            }
            Err(e) => res.errors.push(format!("{}: {e}", item.path)),
        }
    }
    found.retain(|l| !gone.contains(&l.id));
    res
}

#[cfg(test)]
mod tests {
    #[test]
    fn readable_store_names() {
        assert_eq!(super::readable("Microsoft.WindowsCalculator"), "Windows Calculator");
        assert_eq!(super::readable("Clipchamp.Clipchamp"), "Clipchamp");
    }

    #[test]
    fn within_ignores_case_and_needs_whole_folders() {
        assert!(super::within(r"C:\Users\A\AppData\Roaming\Foo", r"c:\users\a\appdata\roaming\foo"));
        assert!(super::within(r"C:\ProgramData\Foo\Bar", r"C:\ProgramData\Foo\"));
        assert!(!super::within(r"C:\ProgramData\FooBar", r"C:\ProgramData\Foo"));
        assert!(!super::within(r"C:\ProgramData", r"C:\ProgramData\Foo"));
    }

    #[test]
    fn stems_drop_the_shortcut_extension() {
        assert_eq!(super::stem("Foo.lnk"), "Foo");
        assert_eq!(super::stem("Foo.LNK"), "Foo");
        assert_eq!(super::stem("Foo"), "Foo");
    }
}
