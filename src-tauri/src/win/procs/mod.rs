//! The Processes page: what runs, grouped by program, with its load and the facts behind the
//! trust shown for it. Reading needs no administrator; Windows hides some details of system
//! processes from a normal user, and the page says so.

pub mod gpu;
pub mod services;
pub mod sign;
pub mod startup;

use crate::taskman::trust::{place_of, Dirs};
use crate::taskman::{is_critical, is_pseudo, judge, Facts, ProcessGroup, ProcessSnapshot, Signature, StartupEntry, Trust};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::Security::{GetTokenInformation, LookupAccountSidW, TokenUser, SID_NAME_USE, TOKEN_QUERY, TOKEN_USER};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    GetProcessIoCounters, GetProcessTimes, GetSystemTimes, IsProcessCritical, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
    TerminateProcess, IO_COUNTERS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};
use windows::Win32::UI::Shell::IsUserAnAdmin;

/// COM on this thread for as long as it lives, released only when this call started it.
pub struct Com(bool);

impl Com {
    pub fn init() -> Com {
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() })
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn ticks(t: FILETIME) -> u64 {
    ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64
}

/// A FILETIME to milliseconds since 1970.
fn unix_ms(t: u64) -> Option<i64> {
    (t > 116_444_736_000_000_000).then(|| ((t - 116_444_736_000_000_000) / 10_000) as i64)
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn open(pid: u32, rights: windows::Win32::System::Threading::PROCESS_ACCESS_RIGHTS) -> Option<Handle> {
    unsafe { OpenProcess(rights, false, pid).ok().map(Handle) }
}

fn image_path(h: &Handle) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;
    unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size).ok()? };
    Some(String::from_utf16_lossy(&buf[..size as usize]))
}

fn user_of(h: &Handle) -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(h.0, TOKEN_QUERY, &mut token).ok()?;
        let token = Handle(token);
        let mut len = 0u32;
        let _ = GetTokenInformation(token.0, TokenUser, None, 0, &mut len);
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        GetTokenInformation(token.0, TokenUser, Some(buf.as_mut_ptr() as *mut _), len, &mut len).ok()?;
        let sid = (*(buf.as_ptr() as *const TOKEN_USER)).User.Sid;
        let (mut name, mut domain) = ([0u16; 256], [0u16; 256]);
        let (mut nl, mut dl) = (name.len() as u32, domain.len() as u32);
        let mut kind = SID_NAME_USE::default();
        LookupAccountSidW(None, sid, Some(PWSTR(name.as_mut_ptr())), &mut nl, Some(PWSTR(domain.as_mut_ptr())), &mut dl, &mut kind).ok()?;
        Some(String::from_utf16_lossy(&name[..nl as usize]))
    }
}

/// What does not change while a process lives.
#[derive(Clone)]
struct Info {
    path: Option<String>,
    user: Option<String>,
}

#[derive(Clone, Copy)]
struct Sample {
    created: u64,
    cpu: u64,
    read: u64,
    write: u64,
}

struct Proc {
    pid: u32,
    name: String,
    info: Info,
    sample: Option<Sample>,
    memory: u64,
}

struct State {
    at: Instant,
    samples: HashMap<u32, Sample>,
    infos: HashMap<(u32, u64), Info>,
    gpu: Option<gpu::GpuQuery>,
    gpu_tried: bool,
    autostart: Option<(Instant, HashSet<String>)>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn processes() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let snap = Handle(snap);
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap.0, &mut e).is_ok();
        while ok {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            out.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..n])));
            ok = Process32NextW(snap.0, &mut e).is_ok();
        }
    }
    out
}

fn read(pid: u32, name: String, infos: &mut HashMap<(u32, u64), Info>) -> Proc {
    let empty = Proc { pid, name: name.clone(), info: Info { path: None, user: None }, sample: None, memory: 0 };
    let Some(h) = open(pid, PROCESS_QUERY_LIMITED_INFORMATION) else { return empty };
    unsafe {
        let (mut c, mut x, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let times = GetProcessTimes(h.0, &mut c, &mut x, &mut k, &mut u).is_ok();
        let mut io = IO_COUNTERS::default();
        let io_ok = GetProcessIoCounters(h.0, &mut io).is_ok();
        let mut mem = PROCESS_MEMORY_COUNTERS_EX2 { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
        let memory = if GetProcessMemoryInfo(h.0, &mut mem as *mut _ as *mut PROCESS_MEMORY_COUNTERS, mem.cb).is_ok() {
            mem.PrivateWorkingSetSize as u64
        } else {
            0
        };
        let created = if times { ticks(c) } else { 0 };
        let info = infos.entry((pid, created)).or_insert_with(|| Info { path: image_path(&h), user: user_of(&h) }).clone();
        let sample = times.then(|| Sample {
            created,
            cpu: ticks(k) + ticks(u),
            read: if io_ok { io.ReadTransferCount } else { 0 },
            write: if io_ok { io.WriteTransferCount } else { 0 },
        });
        Proc { pid, name, info, sample, memory }
    }
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn dirs() -> Dirs {
    let low = |v: Vec<Option<String>>| v.into_iter().flatten().map(|s| s.to_lowercase()).collect::<Vec<_>>();
    let root = env("SystemRoot");
    let profile = env("USERPROFILE");
    Dirs {
        windows: low(vec![root.clone()]),
        program_files: low(vec![env("ProgramFiles"), env("ProgramFiles(x86)"), env("ProgramW6432")]),
        temp: low(vec![env("TEMP"), env("TMP"), root.map(|r| format!(r"{r}\Temp"))]),
        downloads: low(vec![profile.map(|p| format!(r"{p}\Downloads"))]),
        appdata: low(vec![env("LOCALAPPDATA"), env("APPDATA")]),
    }
}

fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_string()
}

pub fn admin() -> bool {
    unsafe { IsUserAnAdmin().as_bool() }
}

/// Every enabled file that starts with Windows, in lower case, read again after a minute.
fn autostart_set(state: &mut State) -> HashSet<String> {
    if let Some((at, set)) = &state.autostart {
        if at.elapsed() < Duration::from_secs(60) {
            return set.clone();
        }
    }
    let set: HashSet<String> = {
        let _com = Com::init();
        startup::autostart_paths(&startup::raw()).into_iter().collect()
    };
    state.autostart = Some((Instant::now(), set.clone()));
    set
}

fn trust_for(name: &str, path: Option<&str>, service: bool, autostart: bool, dirs: &Dirs, wait: bool) -> Trust {
    let signature = match path {
        Some(p) if wait => sign::checked(p),
        Some(p) => match sign::cached_or_queue(p) {
            Some(s) => s,
            None => return Trust::pending(),
        },
        None => Signature::Unknown,
    };
    judge(&Facts {
        name: name.to_lowercase(),
        path: path.map(str::to_string),
        place: path.map(|p| place_of(p, dirs)).unwrap_or(crate::taskman::Place::Other),
        signature,
        service,
        autostart,
    })
}

/// One reading. Loads are measured since the previous one; a first call reads twice.
pub fn snapshot() -> ProcessSnapshot {
    let Ok(mut guard) = STATE.lock() else { return ProcessSnapshot::default() };
    let stale = !matches!(guard.as_ref(), Some(s) if s.at.elapsed() <= Duration::from_secs(10));
    if stale {
        let mut fresh = State {
            at: Instant::now(),
            samples: HashMap::new(),
            infos: guard.take().map(|s| s.infos).unwrap_or_default(),
            gpu: None,
            gpu_tried: false,
            autostart: None,
        };
        fresh.gpu = gpu::GpuQuery::open();
        fresh.gpu_tried = true;
        for (pid, name) in processes() {
            if let Some(s) = read(pid, name, &mut fresh.infos).sample {
                fresh.samples.insert(pid, s);
            }
        }
        fresh.at = Instant::now();
        let _ = system_cpu();
        *guard = Some(fresh);
        drop(guard);
        std::thread::sleep(Duration::from_millis(400));
        guard = match STATE.lock() {
            Ok(g) => g,
            Err(_) => return ProcessSnapshot::default(),
        };
    }
    let Some(state) = guard.as_mut() else { return ProcessSnapshot::default() };
    if !state.gpu_tried {
        state.gpu = gpu::GpuQuery::open();
        state.gpu_tried = true;
    }

    let elapsed = state.at.elapsed().as_secs_f64().max(0.05);
    let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    let list: Vec<Proc> = processes().into_iter().map(|(pid, name)| read(pid, name, &mut state.infos)).collect();
    let gpu_load = state.gpu.as_ref().and_then(|g| g.read());
    let services = services::by_pid();
    let autostart = autostart_set(state);
    let dirs = dirs();
    let own = std::process::id();

    let mut groups: HashMap<String, ProcessGroup> = HashMap::new();
    let mut samples = HashMap::new();
    for p in list {
        let (cpu, read, write) = match (p.sample, state.samples.get(&p.pid)) {
            (Some(now), Some(before)) if now.created == before.created => (
                (now.cpu.saturating_sub(before.cpu) as f64 / 1e7) / (elapsed * cpus) * 100.0,
                now.read.saturating_sub(before.read) as f64 / elapsed,
                now.write.saturating_sub(before.write) as f64 / elapsed,
            ),
            _ => (0.0, 0.0, 0.0),
        };
        if let Some(s) = p.sample {
            samples.insert(p.pid, s);
        }
        let key = match &p.info.path {
            Some(path) => path.to_lowercase(),
            None => format!("name:{}", p.name.to_lowercase()),
        };
        let display = p.info.path.as_deref().map(file_name).unwrap_or_else(|| p.name.clone());
        let g = groups.entry(key.clone()).or_insert_with(|| ProcessGroup {
            key,
            name: display,
            path: p.info.path.clone(),
            pids: Vec::new(),
            cpu: 0.0,
            memory: 0,
            disk_read: 0.0,
            disk_write: 0.0,
            gpu: gpu_load.as_ref().map(|_| 0.0),
            user: None,
            started: None,
            services: Vec::new(),
            autostart: false,
            critical: false,
            trust: Trust::pending(),
        });
        g.pids.push(p.pid);
        g.cpu += cpu;
        g.memory += p.memory;
        g.disk_read += read;
        g.disk_write += write;
        if let (Some(total), Some(map)) = (g.gpu.as_mut(), gpu_load.as_ref()) {
            *total = (*total + map.get(&p.pid).copied().unwrap_or(0.0)).min(100.0);
        }
        if g.user.is_none() {
            g.user = p.info.user.clone();
        }
        if let Some(ms) = p.sample.and_then(|s| unix_ms(s.created)) {
            g.started = Some(g.started.map_or(ms, |m| m.min(ms)));
        }
        if let Some(names) = services.get(&p.pid) {
            g.services.extend(names.iter().cloned());
        }
        g.critical |= is_critical(&p.name) || p.pid == 0 || p.pid == 4 || p.pid == own;
    }
    for g in groups.values_mut() {
        g.cpu = g.cpu.min(100.0);
        g.services.sort();
        g.services.dedup();
        g.autostart = g.path.as_ref().is_some_and(|p| autostart.contains(&p.to_lowercase()));
        let pseudo = g.path.is_none() && is_pseudo(&g.name);
        g.trust = trust_for(&g.name, g.path.as_deref(), !g.services.is_empty(), g.autostart, &dirs, false);
        if pseudo {
            g.critical = true;
        }
    }
    state.samples = samples;
    state.at = Instant::now();
    // Forget the details of processes that ended.
    let alive: HashSet<u32> = state.samples.keys().copied().collect();
    state.infos.retain(|(pid, _), _| alive.contains(pid));

    let cpu_total = system_cpu();
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
    let mut groups: Vec<ProcessGroup> = groups.into_values().collect();
    groups.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.memory.cmp(&a.memory)));
    ProcessSnapshot {
        groups,
        cpu_total,
        memory_used: m.ullTotalPhys.saturating_sub(m.ullAvailPhys),
        memory_total: m.ullTotalPhys,
        gpu_available: gpu_load.is_some(),
        admin: admin(),
    }
}

static SYSTEM: Mutex<Option<(u64, u64)>> = Mutex::new(None);

/// Processor load of the whole PC since the last reading, in percent.
fn system_cpu() -> f64 {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
        return 0.0;
    }
    let (idle, busy) = (ticks(idle), ticks(kernel) + ticks(user));
    let Ok(mut last) = SYSTEM.lock() else { return 0.0 };
    let out = match *last {
        Some((i, b)) if busy > b => {
            let total = (busy - b) as f64;
            ((total - idle.saturating_sub(i) as f64) / total * 100.0).clamp(0.0, 100.0)
        }
        _ => 0.0,
    };
    *last = Some((idle, busy));
    out
}

/// Ends every process of a program. Refuses Windows' critical processes and Akmē itself.
pub fn end(key: &str, pids: &[u32]) -> Result<u32, String> {
    let own = std::process::id();
    let mut handles = Vec::new();
    for &pid in pids {
        if pid == 0 || pid == 4 {
            return Err("This is part of Windows and cannot be ended.".into());
        }
        if pid == own {
            return Err("Akmē does not end itself from here.".into());
        }
        let Some(h) = open(pid, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE) else {
            // Already gone, or Windows refuses: checked below with the others.
            continue;
        };
        let path = image_path(&h);
        let same = match &path {
            Some(p) => p.to_lowercase() == key,
            None => false,
        };
        if !same {
            // The id now belongs to another program: leave it alone.
            continue;
        }
        let name = path.as_deref().map(file_name).unwrap_or_default();
        let mut critical = windows::core::BOOL::default();
        let flagged = unsafe { IsProcessCritical(h.0, &mut critical) }.is_ok() && critical.as_bool();
        if is_critical(&name) || flagged {
            return Err("Windows needs this process to run. Ending it would stop the PC.".into());
        }
        handles.push(h);
    }
    if handles.is_empty() {
        return Err("Windows did not let Akmē end it. It may need administrator, or it already ended.".into());
    }
    let mut ended = 0;
    for h in &handles {
        if unsafe { TerminateProcess(h.0, 1) }.is_ok() {
            ended += 1;
        }
    }
    if ended == 0 {
        return Err("Windows did not let Akmē end it. It may need administrator.".into());
    }
    Ok(ended)
}

/// Shows the file selected in Explorer.
pub fn reveal(path: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    if !std::path::Path::new(path).exists() || path.contains('"') {
        return Err("The file is no longer there.".into());
    }
    std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{path}\"")).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// What starts with Windows, each file checked now.
pub fn startup_list() -> Vec<StartupEntry> {
    let _com = Com::init();
    let dirs = dirs();
    startup::entries(startup::raw(), |p, autostart| trust_for(&file_name(p), Some(p), false, autostart, &dirs, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filetime_to_unix() {
        assert_eq!(unix_ms(116_444_736_000_000_000 + 10_000), Some(1));
        assert_eq!(unix_ms(0), None);
    }

    /// Read only: one reading of this PC. Run with --ignored --nocapture.
    #[test]
    #[ignore]
    fn reads_this_pc() {
        let s = snapshot();
        println!("{} programs, cpu {:.1}%, gpu {}", s.groups.len(), s.cpu_total, s.gpu_available);
        for g in s.groups.iter().take(8) {
            println!("{:30} {:>3} {:6.1}% {:>8} KB {:?}", g.name, g.pids.len(), g.cpu, g.memory / 1024, g.trust.level);
        }
        assert!(s.groups.iter().any(|g| g.name.eq_ignore_ascii_case("explorer.exe")));
        let list = startup_list();
        for e in &list {
            println!("{} | {} | {:?} | {:?}", e.name, e.source, e.enabled, e.trust.level);
        }
    }
}
