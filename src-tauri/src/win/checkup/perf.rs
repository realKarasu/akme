//! The performance diagnostic on Windows: reads the settings that cost frames, then loads the
//! processor, memory and graphics card while the sensors are read every second. The rules are
//! in `crate::checkup::perf`.

use super::wmi::{Get, Wmi};
use super::{events, gpubench, now};
use crate::checkup::bench;
use crate::checkup::perf::{self, Busy, LoadRun, PerfGpu, PerfMachine, PerfMode, PerfRam, PerfReport, PerfScores, PerfScreen, Stability};
use crate::checkup::CheckupProgress;
use crate::win::hardware::{self, gpus};
use crate::win::procs::{self, Com};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Graphics::Gdi::{EnumDisplayDevicesW, EnumDisplaySettingsW, DEVMODEW, DISPLAY_DEVICEW, ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE};
use windows::Win32::System::Power::{GetSystemPowerStatus, PowerReadACValueIndex, PowerReadDCValueIndex, SYSTEM_POWER_STATUS};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

static RUNNING: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);

/// Stops the diagnostic that runs, at the end of the second under way.
pub fn cancel() {
    CANCEL.store(true, Ordering::Relaxed);
}

struct Running;

impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::Relaxed);
        hardware::stop();
    }
}

/// Seconds each load test lasts.
struct Plan {
    single: u64,
    multi: u64,
    gpu: u64,
    ram_errors: u64,
    stress: u64,
}

fn plan(mode: PerfMode) -> Plan {
    match mode {
        PerfMode::Quick => Plan { single: 0, multi: 0, gpu: 0, ram_errors: 0, stress: 0 },
        PerfMode::Standard => Plan { single: 15, multi: 30, gpu: 45, ram_errors: 0, stress: 0 },
        PerfMode::Full => Plan { single: 20, multi: 60, gpu: 60, ram_errors: 300, stress: 1200 },
    }
}

/// Runs the diagnostic. Blocking: call it off the interface thread.
pub fn run(mode: PerfMode, modules: Option<PathBuf>, progress: impl Fn(CheckupProgress) + Sync) -> Result<PerfReport, String> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("A diagnostic is already running.".into());
    }
    let _running = Running;
    CANCEL.store(false, Ordering::Relaxed);
    let _com = Com::init();
    let started = Instant::now();
    let p = plan(mode);
    let total = match mode {
        PerfMode::Quick => 2,
        PerfMode::Standard => 6,
        PerfMode::Full => 8,
    };
    let step = |n: u32, label: &str| progress(CheckupProgress { step: n, total, label: label.into() });
    let mut gaps = Vec::new();

    step(1, "Reading the PC");
    let hw = hardware::report()?;
    let mut machine = machine(&hw, &mut gaps);
    step(2, "Programs at rest");
    idle(&mut machine);

    let mut report = PerfReport {
        mode,
        at: now(),
        admin: procs::admin(),
        version: env!("CARGO_PKG_VERSION").into(),
        machine,
        scores: None,
        stability: None,
        findings: Vec::new(),
        gaps,
    };
    if mode == PerfMode::Quick {
        report.findings = perf::diagnose(&report);
        return Ok(report);
    }

    // The discrete card with the most memory, or the only one there is.
    let target = report.machine.gpus.iter().filter(|g| !g.luid.is_empty()).max_by_key(|g| (!g.integrated, g.vram_mb)).cloned();
    let luid = target.as_ref().map(|g| g.luid.clone()).unwrap_or_default();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    // The first reading opens the sensors, which can take a few seconds.
    let _ = hardware::live(modules.clone());
    let watch = Watch { modules: &modules, luid: &luid, progress: &progress, total };
    let mut scores = PerfScores { gpu_name: target.as_ref().map(|g| g.name.clone()), ..Default::default() };
    let mut errors = (0u64, 0u64);

    let (single, _) = watch.run(3, "Processor, one core", p.single, || bench::cpu(1, Duration::from_secs(p.single), &CANCEL));
    stopped()?;
    scores.cpu_single = Some(single.score);
    errors.0 += single.errors;

    let (multi, s) = watch.run(4, "Processor, all cores", p.multi, || bench::cpu(threads, Duration::from_secs(p.multi), &CANCEL));
    stopped()?;
    scores.cpu_multi = Some(multi.score);
    scores.cpu_load = s.cpu(p.multi);
    errors.0 += multi.errors;

    step(5, "Memory speed");
    scores.memory_read_gbps = bench::memory_read(threads, 512);
    scores.memory_latency_ns = bench::memory_latency(256);
    stopped()?;

    if luid.is_empty() {
        report.gaps.push("The graphics card test: no card Direct3D could use.".into());
    } else {
        let (gpu, s) = watch.run(6, "Graphics card", p.gpu, || gpubench::run(&luid, Duration::from_secs(p.gpu), &CANCEL));
        stopped()?;
        match gpu {
            Ok(g) => {
                scores.gpu_gflops = Some(g.gflops);
                errors.1 += g.errors;
            }
            Err(e) => report.gaps.push(format!("The graphics card test: {e}")),
        }
        scores.gpu_load = s.gpu(p.gpu);
        if let (Some(link), Some(g)) = (s.link, report.machine.gpus.iter_mut().find(|g| g.luid == luid)) {
            g.load_link = Some(link);
        }
    }
    report.scores = Some(scores);

    if mode == PerfMode::Full {
        let free = free_memory_mb();
        let mb = ((free as f64 * 0.7) as usize).min(48 * 1024);
        let (ram, _) = watch.run(7, "Memory errors", p.ram_errors, || bench::memory_errors(threads, mb, Duration::from_secs(p.ram_errors), &CANCEL));
        stopped()?;
        let (ram_errors, ram_passes) = ram.unwrap_or_else(|| {
            report.gaps.push(format!("The memory error test: Windows did not give {} GB.", mb / 1024));
            (0, 0)
        });

        let cpu_threads = threads.saturating_sub(1).max(1);
        let ((cpu, gpu), s) = watch.run(8, "Stress: processor and graphics card", p.stress, || {
            std::thread::scope(|sc| {
                let gpu = sc.spawn(|| (!luid.is_empty()).then(|| gpubench::run(&luid, Duration::from_secs(p.stress), &CANCEL)));
                let cpu = bench::cpu(cpu_threads, Duration::from_secs(p.stress), &CANCEL);
                (cpu, gpu.join().ok().flatten())
            })
        });
        stopped()?;
        let gpu_errors = match gpu {
            Some(Ok(g)) => g.errors,
            Some(Err(e)) => {
                report.gaps.push(format!("The graphics card stress: {e}"));
                0
            }
            None => 0,
        };
        report.stability = Some(Stability {
            minutes: (p.stress / 60) as u32,
            cpu_errors: errors.0 + cpu.errors,
            ram_errors,
            ram_tested_mb: if ram_passes > 0 { mb as u64 } else { 0 },
            ram_passes,
            gpu_errors: errors.1 + gpu_errors,
            whea_new: events::whea(started.elapsed().as_millis() as u64 + 1000),
            cpu_load: s.cpu(p.stress),
            gpu_load: s.gpu(p.stress),
        });
    } else if errors != (0, 0) {
        // A wrong answer in the short tests matters as much as in the long ones.
        report.stability = Some(Stability { cpu_errors: errors.0, gpu_errors: errors.1, ..Default::default() });
    }
    report.at = now();
    report.findings = perf::diagnose(&report);
    Ok(report)
}

fn stopped() -> Result<(), String> {
    if CANCEL.load(Ordering::Relaxed) {
        Err("Stopped.".into())
    } else {
        Ok(())
    }
}

/// Sensor readings taken once a second during one test.
#[derive(Default)]
struct Series {
    cpu: [Vec<f32>; 4],
    gpu: [Vec<f32>; 5],
    /// The graphics card's PCIe link, read a few seconds into the test.
    link: Option<String>,
}

impl Series {
    fn cpu(&self, secs: u64) -> Option<LoadRun> {
        let [mhz, temp, watts, load] = &self.cpu;
        let r = perf::load_run(secs as u32, mhz, temp, &[], watts, load);
        (r.start_mhz.is_some() || r.max_temp.is_some()).then_some(r)
    }

    fn gpu(&self, secs: u64) -> Option<LoadRun> {
        let [mhz, temp, hot, watts, load] = &self.gpu;
        let r = perf::load_run(secs as u32, mhz, temp, hot, watts, load);
        (r.start_mhz.is_some() || r.max_temp.is_some()).then_some(r)
    }
}

struct Watch<'a, P: Fn(CheckupProgress) + Sync> {
    modules: &'a Option<PathBuf>,
    luid: &'a str,
    progress: &'a P,
    total: u32,
}

impl<P: Fn(CheckupProgress) + Sync> Watch<'_, P> {
    /// Runs `work` on its own thread and reads the sensors every second until it ends.
    fn run<T: Send>(&self, step: u32, label: &str, secs: u64, work: impl FnOnce() -> T + Send) -> (T, Series) {
        let mut s = Series::default();
        let start = Instant::now();
        let out = std::thread::scope(|sc| {
            let job = sc.spawn(work);
            while !job.is_finished() {
                let left = secs.saturating_sub(start.elapsed().as_secs());
                let label = match left {
                    0 => label.to_string(),
                    l if l >= 120 => format!("{label}, {} min left", l.div_ceil(60)),
                    l => format!("{label}, {l} s left"),
                };
                (self.progress)(CheckupProgress { step, total: self.total, label });
                self.sample(&mut s);
                std::thread::sleep(Duration::from_millis(1000));
            }
            job.join().unwrap_or_else(|e| std::panic::resume_unwind(e))
        });
        (out, s)
    }

    fn sample(&self, s: &mut Series) {
        let Ok(r) = hardware::live(self.modules.clone()) else { return };
        for (list, v) in s.cpu.iter_mut().zip([r.cpu.mhz, r.cpu.package_temp, r.cpu.package_watts, r.cpu.load]) {
            list.extend(v);
        }
        if let Some(g) = r.gpus.iter().find(|g| g.luid == self.luid) {
            for (list, v) in s.gpu.iter_mut().zip([g.core_mhz, g.temp, g.hotspot, g.power_w, g.load]) {
                list.extend(v);
            }
            // Cards slow their link at rest: read it once the load has settled.
            if s.link.is_none() && s.gpu[4].len() == 5 {
                s.link = gpus::list().into_iter().find(|x| x.luid == self.luid).and_then(|x| x.link);
            }
        }
    }
}

fn machine(hw: &hardware::HardwareReport, gaps: &mut Vec<String>) -> PerfMachine {
    let opt = |s: &Option<String>| s.clone().unwrap_or_default();
    let board = [hw.board.maker.as_deref(), hw.board.model.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ");
    let (laptop, on_battery) = battery();
    let plan = super::security::power_plan();
    let (cpu_max, cpu_min) = cpu_limits(on_battery);
    let (vbs, hvci) = device_guard();
    if hvci.is_none() {
        gaps.push("Memory integrity: Windows did not say whether it is on.".into());
    }
    let whea = events::whea(30 * 24 * 3600 * 1000);
    if whea.is_none() {
        gaps.push("Hardware errors: the System event log could not be read.".into());
    }
    PerfMachine {
        cpu: hw.cpu.name.clone(),
        cores: hw.cpu.cores,
        threads: hw.cpu.threads,
        base_mhz: hw.cpu.base_mhz,
        board,
        bios: opt(&hw.board.bios_version),
        windows: windows_name(),
        ram_mb: hw.memory.total_mb,
        ram: hw
            .memory
            .modules
            .iter()
            .map(|m| PerfRam {
                slot: opt(&m.slot),
                size_mb: m.size_mb,
                rated: m.speed_mts,
                configured: m.configured_mts,
                part: opt(&m.part_number),
            })
            .collect(),
        ram_slots: hw.memory.slots,
        gpus: hw
            .gpus
            .iter()
            .map(|g| PerfGpu {
                name: g.name.clone(),
                integrated: g.integrated,
                vram_mb: g.vram_mb,
                driver: g.driver_version.clone(),
                link: g.link.clone(),
                max_link: g.max_link.clone(),
                load_link: None,
                luid: g.luid.clone(),
            })
            .collect(),
        screens: screens(),
        laptop,
        on_battery,
        power_plan: plan.as_ref().map(|p| p.name.clone()).unwrap_or_default(),
        power_kind: plan.map(|p| p.kind).unwrap_or_default(),
        cpu_max_percent: cpu_max,
        cpu_min_percent: cpu_min,
        vbs,
        hvci,
        game_mode: reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\GameBar", "AutoGameModeEnabled").unwrap_or(1) == 1,
        background_recording: reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "HistoricalCaptureEnabled") == Some(1),
        hags: reg_u32(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode").map(|v| v == 2),
        idle_cpu: 0.0,
        busy: Vec::new(),
        whea_month: whea,
    }
}

/// What uses the processor while nothing should, leaving Akmē out.
fn idle(m: &mut PerfMachine) {
    let me = std::process::id();
    let snap = procs::snapshot();
    let mut busy: Vec<Busy> = snap
        .groups
        .iter()
        .filter(|g| g.cpu >= 1.0 && !g.pids.contains(&me))
        .map(|g| Busy { name: g.name.clone(), cpu: g.cpu as f32 })
        .collect();
    busy.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
    busy.truncate(8);
    let mine: f64 = snap.groups.iter().filter(|g| g.pids.contains(&me)).map(|g| g.cpu).sum();
    m.idle_cpu = (snap.cpu_total - mine).max(0.0) as f32;
    m.busy = busy;
}

fn reg_u32(root: winreg::HKEY, path: &str, name: &str) -> Option<u32> {
    RegKey::predef(root).open_subkey(path).ok()?.get_value(name).ok()
}

fn windows_name() -> String {
    let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") else { return String::new() };
    let get = |n: &str| k.get_value::<String, _>(n).unwrap_or_default();
    let build = get("CurrentBuild");
    let ubr = k.get_value::<u32, _>("UBR").map(|u| format!(".{u}")).unwrap_or_default();
    // ProductName still says Windows 10 on Windows 11.
    let family = if build.parse::<u32>().unwrap_or(0) >= 22000 { "Windows 11" } else { "Windows 10" };
    format!("{family} {} ({build}{ubr})", get("DisplayVersion"))
}

/// (has a battery, runs on it).
fn battery() -> (bool, bool) {
    let mut s = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut s) }.is_err() {
        return (false, false);
    }
    let has = s.BatteryFlag & 128 == 0 && s.BatteryFlag != 255;
    (has, has && s.ACLineStatus == 0)
}

/// Maximum and minimum processor state of the plan in use, for the power source in use.
fn cpu_limits(on_battery: bool) -> (Option<u32>, Option<u32>) {
    const SUB: GUID = GUID::from_u128(0x54533251_82be_4824_96c1_47b60b740d00);
    const MAX: GUID = GUID::from_u128(0xbc5038f7_23e0_4960_96da_33abaf5935ec);
    const MIN: GUID = GUID::from_u128(0x893dee8e_2bef_41e0_89c6_b55d0929964c);
    let Some(scheme) = crate::win::optimizer::active_scheme() else { return (None, None) };
    let read = |setting: &GUID| {
        let mut v = 0u32;
        let err = unsafe {
            if on_battery {
                PowerReadDCValueIndex(None, Some(&scheme), Some(&SUB), Some(setting), &mut v)
            } else {
                PowerReadACValueIndex(None, Some(&scheme), Some(&SUB), Some(setting), &mut v).0
            }
        };
        (err == 0).then_some(v)
    };
    (read(&MAX), read(&MIN))
}

/// (virtualization-based security runs, memory integrity runs).
fn device_guard() -> (Option<bool>, Option<bool>) {
    let Some(rows) = Wmi::connect(r"ROOT\Microsoft\Windows\DeviceGuard")
        .and_then(|w| w.query("SELECT VirtualizationBasedSecurityStatus, SecurityServicesRunning FROM Win32_DeviceGuard", &["VirtualizationBasedSecurityStatus", "SecurityServicesRunning"]))
    else {
        return (None, None);
    };
    let Some(r) = rows.first() else { return (None, None) };
    (Some(r.num("VirtualizationBasedSecurityStatus") == Some(2)), Some(r.nums("SecurityServicesRunning").contains(&2)))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn text(w: &[u16]) -> String {
    String::from_utf16_lossy(&w[..w.iter().position(|&c| c == 0).unwrap_or(w.len())])
}

/// Each screen with its refresh rate, the best one its current resolution allows, and the
/// adapter that draws it.
fn screens() -> Vec<PerfScreen> {
    let mut adapters = Vec::new();
    for i in 0.. {
        let mut d = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), i, &mut d, 0) }.as_bool() {
            break;
        }
        adapters.push((text(&d.DeviceName), text(&d.DeviceString)));
    }
    crate::win::display::enumerate()
        .into_iter()
        .filter_map(|m| {
            let id = wide(&m.id);
            let mode = |n: ENUM_DISPLAY_SETTINGS_MODE| {
                let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
                unsafe { EnumDisplaySettingsW(PCWSTR(id.as_ptr()), n, &mut dm) }.as_bool().then_some((dm.dmPelsWidth, dm.dmPelsHeight, dm.dmDisplayFrequency))
            };
            let (w, h, hz) = mode(ENUM_CURRENT_SETTINGS)?;
            let max_hz = (0..).map_while(|n| mode(ENUM_DISPLAY_SETTINGS_MODE(n))).filter(|&(mw, mh, _)| (mw, mh) == (w, h)).map(|(_, _, f)| f).max().unwrap_or(hz);
            let gpu = adapters.iter().find(|(name, _)| *name == m.id).map(|(_, s)| s.clone()).unwrap_or_default();
            Some(PerfScreen { name: m.label, width: w, height: h, hz, max_hz: max_hz.max(hz), gpu })
        })
        .collect()
}

fn free_memory_mb() -> u64 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m).map_or(0, |_| m.ullAvailPhys / (1024 * 1024)) }
}

#[cfg(test)]
mod tests {
    /// Reads this PC and loads it for a few minutes:
    /// `cargo test -- --ignored perf_on_this_pc --nocapture`.
    #[test]
    #[ignore]
    fn perf_on_this_pc() {
        let mode = if std::env::var("PERF_QUICK").is_ok() { super::PerfMode::Quick } else { super::PerfMode::Standard };
        let r = super::run(mode, None, |p| eprintln!("{}/{} {}", p.step, p.total, p.label)).unwrap();
        eprintln!("{}", serde_json::to_string_pretty(&r).unwrap());
    }
}
