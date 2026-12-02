//! The fans page: motherboard fans through the Super I/O chip, graphics card fans through the
//! driver, and a controller that sets them from temperatures once a second.
//!
//! Safety rules kept everywhere below:
//! - only known chips with a known register map are written (`Writable::Yes`);
//! - every write saves the original mode and duty first, and `restore_all` puts them back;
//! - `restore_all` runs when Akmē quits, on a panic, on Ctrl+C or Ctrl+Break, when Windows
//!   ends the session, and when the controller is dropped;
//! - saved fan settings only drive the fans after the user applies them, or at startup when
//!   "Apply at startup" is on.

mod control;
mod gpu;
mod ite;
mod nuvoton;
mod superio;

use crate::settings::{FanMode, FanProfile, FanSettings};
use crate::win::hardware::{self, GpuInfo, LiveReading};
use control::{Decision, FanState};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once, PoisonError};
use std::time::Duration;
use superio::{DetectError, SuperIo, Writable};

/// Ticks between two writes of an unchanged duty, in case the firmware took a fan back.
const REWRITE_TICKS: u32 = 10;
/// Ticks each calibration step holds before its speed is read.
const CALIBRATION_HOLD: u32 = 4;
const STOPPED: &str = "The fan controller stopped.";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FanInfo {
    pub id: String,
    /// The chip's name for the fan ("Fan 2").
    pub name: String,
    /// "Motherboard (Nuvoton NCT6798D)" or the card's name.
    pub group: String,
    pub rpm: Option<f32>,
    pub percent: Option<f32>,
    pub writable: bool,
    /// Akmē drives the fan right now.
    pub controlled: bool,
    /// Its temperature sources stopped answering and the fail-safe took over.
    pub failed: bool,
    pub note: Option<String>,
    /// (duty, RPM) measured by the last calibration.
    pub calibration: Vec<(f32, f32)>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    pub id: String,
    pub name: String,
    pub temp: Option<f32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChipInfo {
    pub name: String,
    pub writable: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedChip {
    pub name: String,
    pub reason: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BoardState {
    Ready,
    NotAdmin,
    NoDriver,
    NoModule,
    /// PawnIO answered but no known chip was found.
    NoChip,
    Error,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FansStatus {
    pub admin: bool,
    pub board: BoardState,
    pub board_detail: Option<String>,
    pub chips: Vec<ChipInfo>,
    pub skipped: Vec<SkippedChip>,
    pub fans: Vec<FanInfo>,
    pub sources: Vec<SourceInfo>,
    /// The saved settings drive the fans. False until applied, unless applied at startup.
    pub active: bool,
    pub settings: FanSettings,
    /// The fan being calibrated, if any.
    pub calibrating: Option<String>,
}

struct Calibration {
    fan: String,
    steps: Vec<f32>,
    step: usize,
    ticks: u32,
    results: Vec<(f32, f32)>,
}

#[derive(Default)]
struct Slot {
    state: FanState,
    /// Akmē wrote this fan and has not given it back yet.
    manual: bool,
    /// The duty last written and the ticks since.
    written: Option<f32>,
    since: u32,
    calibration: Vec<(f32, f32)>,
}

struct Controller {
    modules: Option<PathBuf>,
    admin: bool,
    board: BoardState,
    board_detail: Option<String>,
    chips: Vec<Box<dyn SuperIo>>,
    skipped: Vec<SkippedChip>,
    gpu_fans: Vec<gpu::GpuFan>,
    settings: FanSettings,
    active: bool,
    slots: HashMap<String, Slot>,
    calibration: Option<Calibration>,
    /// The page is open: keep reading even when no fan is driven.
    watched: bool,
    status: Option<FansStatus>,
}

static FANS: Mutex<Option<Controller>> = Mutex::new(None);
static TICKING: AtomicBool = AtomicBool::new(false);
static GUARDS: Once = Once::new();

fn chip_fan_id(chip: usize, output: usize) -> String {
    format!("board{chip}:{output}")
}

fn chip_source_id(chip: usize, temp: usize) -> String {
    format!("board{chip}:t{temp}")
}

fn gpu_id(luid: &str) -> String {
    format!("gpu:{luid}")
}

/// Settings of a fan that has none saved: left to the firmware. Motherboard headers count as
/// processor fans until the user says otherwise, so the 20 % floor applies to them.
fn default_profile(id: &str) -> FanProfile {
    FanProfile { id: id.to_string(), cpu_fan: id.starts_with("board"), ..FanProfile::default() }
}

impl Controller {
    fn open(modules: Option<PathBuf>, settings: FanSettings) -> Controller {
        let admin = hardware::is_admin();
        let (chips, skipped, board, board_detail) = match superio::detect(modules.as_deref(), admin) {
            Ok((chips, skipped)) => {
                let state = if chips.is_empty() { BoardState::NoChip } else { BoardState::Ready };
                (chips, skipped, state, None)
            }
            Err(DetectError::NotAdmin) => (Vec::new(), Vec::new(), BoardState::NotAdmin, None),
            Err(DetectError::NoDriver) => (Vec::new(), Vec::new(), BoardState::NoDriver, None),
            Err(DetectError::NoModule) => (Vec::new(), Vec::new(), BoardState::NoModule, None),
            Err(DetectError::Other(e)) => (Vec::new(), Vec::new(), BoardState::Error, Some(e)),
        };
        let gpus: Vec<GpuInfo> = hardware::gpus::list();
        Controller {
            modules,
            admin,
            board,
            board_detail,
            chips,
            skipped: skipped.into_iter().map(|s| SkippedChip { name: s.name, reason: s.reason }).collect(),
            gpu_fans: gpu::open(&gpus),
            settings,
            active: false,
            slots: HashMap::new(),
            calibration: None,
            watched: false,
            status: None,
        }
    }

    fn profile(&self, id: &str) -> FanProfile {
        self.settings.fans.iter().find(|p| p.id == id).cloned().unwrap_or_else(|| default_profile(id))
    }

    /// Whether any fan is, or should be, driven by Akmē.
    fn driving(&self) -> bool {
        self.calibration.is_some()
            || self.slots.values().any(|s| s.manual)
            || (self.active && self.settings.fans.iter().any(|p| p.mode != FanMode::Auto))
    }

    fn set_fan(&mut self, id: &str, percent: f32) -> Result<(), String> {
        if let Some(rest) = id.strip_prefix("gpu:") {
            let fan = self.gpu_fans.iter_mut().find(|f| f.luid == rest).ok_or("This card is gone.")?;
            return fan.set(percent);
        }
        let (chip, output) = parse_chip_fan(id).ok_or("Unknown fan.")?;
        let chip = self.chips.get_mut(chip).ok_or("Unknown chip.")?;
        if chip.writable() != Writable::Yes {
            return Err("Akmē only reads this chip.".into());
        }
        chip.set_manual(output, percent)
    }

    fn restore_fan(&mut self, id: &str) {
        if let Some(rest) = id.strip_prefix("gpu:") {
            if let Some(f) = self.gpu_fans.iter_mut().find(|f| f.luid == rest) {
                f.restore();
            }
        } else if let Some((chip, output)) = parse_chip_fan(id) {
            if let Some(c) = self.chips.get_mut(chip) {
                c.restore(output);
            }
        }
        if let Some(s) = self.slots.get_mut(id) {
            s.manual = false;
            s.written = None;
        }
    }

    fn restore_all(&mut self) {
        for c in &mut self.chips {
            c.restore_all();
        }
        for f in &mut self.gpu_fans {
            f.restore();
        }
        for s in self.slots.values_mut() {
            s.manual = false;
            s.written = None;
            s.state = FanState::default();
        }
        self.calibration = None;
    }

    /// Reads everything, decides each fan's duty and writes it.
    fn tick(&mut self) {
        let live: Option<LiveReading> = hardware::live(self.modules.clone()).ok();
        let readings: Vec<_> = self.chips.iter_mut().map(|c| c.read()).collect();

        // Temperature sources.
        let mut sources =
            vec![SourceInfo { id: "cpu".into(), name: "Processor".into(), temp: live.as_ref().and_then(|l| l.cpu.package_temp) }];
        for f in &self.gpu_fans {
            let temp = live.as_ref().and_then(|l| l.gpus.iter().find(|g| g.luid == f.luid)).and_then(|g| g.temp);
            sources.push(SourceInfo { id: gpu_id(&f.luid), name: f.name.clone(), temp });
        }
        for (ci, r) in readings.iter().enumerate() {
            for (ti, (name, temp)) in r.temps.iter().enumerate() {
                sources.push(SourceInfo { id: chip_source_id(ci, ti), name: format!("Motherboard {name}"), temp: *temp });
            }
        }
        let temp_of = |id: &str| sources.iter().find(|s| s.id == id).and_then(|s| s.temp);

        // Fans.
        let mut fans = Vec::new();
        for (ci, r) in readings.iter().enumerate() {
            let chip_writable = self.chips[ci].writable() == Writable::Yes;
            let group = format!("Motherboard ({})", self.chips[ci].name());
            for i in 0..r.fans.len().max(r.controls.len()) {
                let controllable = chip_writable && i < r.controls.len();
                fans.push(FanInfo {
                    id: chip_fan_id(ci, i),
                    name: format!("Fan {}", i + 1),
                    group: group.clone(),
                    rpm: r.fans.get(i).copied().flatten(),
                    percent: r.controls.get(i).copied().flatten(),
                    writable: controllable,
                    controlled: false,
                    failed: false,
                    note: (!chip_writable).then(|| "Akmē only reads this chip.".to_string()),
                    calibration: Vec::new(),
                });
            }
        }
        for f in &self.gpu_fans {
            let (rpm, percent) = f.read(live.as_ref().and_then(|l| l.gpus.iter().find(|g| g.luid == f.luid)));
            fans.push(FanInfo {
                id: gpu_id(&f.luid),
                name: "Fan".into(),
                group: f.name.clone(),
                rpm,
                percent,
                writable: f.writable(),
                controlled: false,
                failed: false,
                note: f.note.clone(),
                calibration: Vec::new(),
            });
        }

        // Calibration steps.
        let mut calibration_target: Option<(String, f32)> = None;
        let mut calibration_done = false;
        if let Some(cal) = self.calibration.as_mut() {
            if let Some(&step) = cal.steps.get(cal.step) {
                cal.ticks += 1;
                if cal.ticks > CALIBRATION_HOLD {
                    let rpm = fans.iter().find(|f| f.id == cal.fan).and_then(|f| f.rpm).unwrap_or(0.0);
                    cal.results.push((step, rpm));
                    cal.step += 1;
                    cal.ticks = 0;
                }
                if let Some(&next) = cal.steps.get(cal.step) {
                    calibration_target = Some((cal.fan.clone(), next));
                } else {
                    calibration_done = true;
                }
            } else {
                calibration_done = true;
            }
        }
        if calibration_done {
            if let Some(cal) = self.calibration.take() {
                let slot = self.slots.entry(cal.fan.clone()).or_default();
                slot.calibration = cal.results;
                slot.state = FanState::default();
            }
        }

        // Decide and write.
        for info in &mut fans {
            if !info.writable {
                continue;
            }
            let profile = self.profile(&info.id);
            let decision = match &calibration_target {
                Some((id, p)) if *id == info.id => Decision::Set(control::bounded(&profile, *p)),
                _ if !self.active => Decision::Auto,
                _ => {
                    let temps: Vec<Option<f32>> = profile.sources.iter().map(|s| temp_of(s)).collect();
                    let slot = self.slots.entry(info.id.clone()).or_default();
                    control::decide(&profile, control::hottest(&temps), &mut slot.state)
                }
            };
            match decision {
                Decision::Auto => {
                    if self.slots.get(&info.id).is_some_and(|s| s.manual) {
                        self.restore_fan(&info.id);
                    }
                }
                Decision::Set(p) => {
                    let p = p.round();
                    let slot = self.slots.entry(info.id.clone()).or_default();
                    slot.since += 1;
                    let due = slot.written != Some(p) || slot.since >= REWRITE_TICKS;
                    if due {
                        let id = info.id.clone();
                        match self.set_fan(&id, p) {
                            Ok(()) => {
                                let slot = self.slots.entry(id).or_default();
                                slot.manual = true;
                                slot.written = Some(p);
                                slot.since = 0;
                            }
                            Err(e) => {
                                // A fan that will not take the duty goes back to the firmware.
                                self.restore_fan(&id);
                                info.note = Some(e);
                            }
                        }
                    }
                }
            }
            if let Some(s) = self.slots.get(&info.id) {
                info.controlled = s.manual;
                info.failed = s.state.failed;
                info.calibration = s.calibration.clone();
            }
        }
        for info in &mut fans {
            if let Some(s) = self.slots.get(&info.id) {
                info.calibration = s.calibration.clone();
            }
        }

        self.status = Some(FansStatus {
            admin: self.admin,
            board: self.board,
            board_detail: self.board_detail.clone(),
            chips: self.chips.iter().map(|c| ChipInfo { name: c.name(), writable: c.writable() == Writable::Yes }).collect(),
            skipped: self.skipped.clone(),
            fans,
            sources,
            active: self.active,
            settings: self.settings.clone(),
            calibrating: self.calibration.as_ref().map(|c| c.fan.clone()),
        });
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.restore_all();
    }
}

fn parse_chip_fan(id: &str) -> Option<(usize, usize)> {
    let rest = id.strip_prefix("board")?;
    let (chip, output) = rest.split_once(':')?;
    Some((chip.parse().ok()?, output.parse().ok()?))
}

fn lock() -> std::sync::MutexGuard<'static, Option<Controller>> {
    FANS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens the controller when needed and starts the tick thread.
fn ensure(modules: Option<PathBuf>, settings: FanSettings) {
    install_guards();
    // TICKING only changes under the controller's lock, so a thread that is just stopping
    // never leaves a new controller without its tick.
    let mut g = lock();
    if g.is_none() {
        *g = Some(Controller::open(modules, settings));
    }
    if TICKING.swap(true, Ordering::SeqCst) {
        return;
    }
    let spawned = std::thread::Builder::new().name("akme-fans".into()).spawn(|| loop {
        std::thread::sleep(Duration::from_secs(1));
        let keep = std::panic::catch_unwind(|| {
            let mut g = lock();
            match g.as_mut() {
                Some(c) => {
                    c.tick();
                    true
                }
                None => {
                    TICKING.store(false, Ordering::SeqCst);
                    false
                }
            }
        });
        match keep {
            Ok(true) => {}
            Ok(false) => break,
            Err(_) => {
                // Something went wrong in a tick: every fan goes back to the firmware.
                let mut g = lock();
                if let Some(c) = g.as_mut() {
                    c.restore_all();
                    c.active = false;
                }
            }
        }
    });
    if spawned.is_err() {
        TICKING.store(false, Ordering::SeqCst);
    }
}

/// What the page shows. Opens the chips and cards on the first call.
pub fn status(modules: Option<PathBuf>, settings: FanSettings) -> Result<FansStatus, String> {
    ensure(modules, settings);
    let mut g = lock();
    let c = g.as_mut().ok_or(STOPPED)?;
    c.watched = true;
    if c.status.is_none() {
        c.tick();
    }
    c.status.clone().ok_or_else(|| STOPPED.to_string())
}

/// The page closed. The controller stays only while it drives a fan.
pub fn unwatch() {
    let mut g = lock();
    if let Some(c) = g.as_mut() {
        c.watched = false;
        if !c.driving() {
            *g = None;
        }
    }
}

/// New settings from the page. They drive the fans from now on.
pub fn apply(modules: Option<PathBuf>, settings: FanSettings) -> Result<FansStatus, String> {
    ensure(modules, settings.clone());
    let mut g = lock();
    let c = g.as_mut().ok_or(STOPPED)?;
    c.settings = settings;
    c.active = true;
    // Fans now in Auto go back to the firmware on the next tick; reset the others' memory so
    // a new curve starts from the current temperature.
    for s in c.slots.values_mut() {
        s.state = FanState::default();
    }
    c.tick();
    c.status.clone().ok_or_else(|| STOPPED.to_string())
}

/// Every fan back to the motherboard and the drivers. The saved settings stay, but stop
/// driving until applied again.
pub fn restore_all() {
    let mut g = lock();
    if let Some(c) = g.as_mut() {
        c.restore_all();
        c.active = false;
        if !c.watched {
            *g = None;
        }
    }
}

/// PawnIO just arrived: the controller opens again, with the board chips, on its next use.
/// Left alone while it drives a fan.
pub fn reopen() {
    let mut g = lock();
    if g.as_ref().is_some_and(|c| !c.driving()) {
        *g = None;
    }
}

/// Runs one fan through a few fixed duties and records its speed at each.
pub fn calibrate(id: &str) -> Result<(), String> {
    let mut g = lock();
    let c = g.as_mut().ok_or("Open the fans page first.")?;
    if c.calibration.is_some() {
        return Err("A calibration is already running.".into());
    }
    let writable = c.status.as_ref().and_then(|s| s.fans.iter().find(|f| f.id == id)).is_some_and(|f| f.writable);
    if !writable {
        return Err("Akmē cannot set this fan.".into());
    }
    let profile = c.profile(id);
    let floor = control::floor(&profile);
    let steps: Vec<f32> = [100.0, 80.0, 60.0, 40.0, 30.0, 20.0].into_iter().filter(|p| *p >= floor).collect();
    c.calibration = Some(Calibration { fan: id.to_string(), steps, step: 0, ticks: 0, results: Vec::new() });
    Ok(())
}

/// At startup, when the user asked for it: the saved settings drive the fans at once.
pub fn apply_at_startup(modules: Option<PathBuf>, settings: FanSettings) {
    if !settings.apply_at_startup || settings.fans.iter().all(|p| p.mode == FanMode::Auto) {
        return;
    }
    std::thread::spawn(move || {
        let _ = apply(modules, settings);
    });
}

/// From the panic hook: the fans go back to the firmware unless the lock is held by the
/// panicking thread, in which case the tick thread's own catch restores them.
pub fn restore_after_panic() {
    for _ in 0..10 {
        match FANS.try_lock() {
            Ok(mut g) => {
                if let Some(c) = g.as_mut() {
                    c.restore_all();
                }
                return;
            }
            Err(std::sync::TryLockError::Poisoned(p)) => {
                if let Some(c) = p.into_inner().as_mut() {
                    c.restore_all();
                }
                return;
            }
            Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// Ctrl+C, Ctrl+Break, closing a console and the end of the session also give the fans back.
fn install_guards() {
    GUARDS.call_once(|| {
        use windows::Win32::System::Console::SetConsoleCtrlHandler;
        unsafe {
            let _ = SetConsoleCtrlHandler(Some(console_handler), true);
        }
        let _ = std::thread::Builder::new().name("akme-fans-session".into()).spawn(session_window);
    });
}

unsafe extern "system" fn console_handler(_ctrl: u32) -> windows::core::BOOL {
    restore_after_panic();
    // Let the default handler end the process.
    false.into()
}

/// A hidden top-level window: only those get WM_QUERYENDSESSION and WM_ENDSESSION.
fn session_window() {
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, TranslateMessage, MSG, WINDOW_EX_STYLE,
        WM_ENDSESSION, WM_QUERYENDSESSION, WNDCLASSW, WS_OVERLAPPED,
    };

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_QUERYENDSESSION => {
                restore_after_panic();
                LRESULT(1)
            }
            WM_ENDSESSION => {
                if wparam.0 != 0 {
                    restore_after_panic();
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class =
            WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module.into(), lpszClassName: w!("AkmeFansSession"), ..Default::default() };
        if RegisterClassW(&class) == 0 {
            return;
        }
        let Ok(_hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("AkmeFansSession"),
            w!("Akmē fans"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        ) else {
            return;
        };
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::FanFailure;

    #[test]
    fn fan_ids_round_trip() {
        assert_eq!(parse_chip_fan(&chip_fan_id(1, 4)), Some((1, 4)));
        assert_eq!(parse_chip_fan("gpu:abc"), None);
        assert_eq!(parse_chip_fan("board0:t2"), None);
    }

    #[test]
    fn unsaved_fans_stay_with_the_firmware() {
        let p = default_profile("board0:1");
        assert_eq!(p.mode, FanMode::Auto);
        assert!(p.cpu_fan, "motherboard headers keep the processor floor until told otherwise");
        assert_eq!(p.on_failure, FanFailure::Full);
        assert!(!default_profile("gpu:x").cpu_fan);
    }
}
