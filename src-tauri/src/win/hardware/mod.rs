//! The hardware page: what is inside the PC, in the spirit of CPU-Z and GPU-Z.
//! The report needs no administrator. Processor temperatures and voltages need the PawnIO
//! driver (installed by the user) and administrator; everything else works without them.

mod cpu;
pub(crate) mod gpus;
mod live;
pub(crate) mod pawnio;
mod sensors;
mod smbios;

use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheInfo {
    pub level: u8,
    /// "Data", "Instruction" or "Unified".
    pub kind: String,
    pub size_kb: u32,
    /// How many of this cache the processor has.
    pub count: u32,
    pub ways: u8,
    pub line_size: u16,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuInfo {
    pub name: String,
    pub vendor: String,
    pub family: u32,
    pub model: u32,
    pub stepping: u32,
    pub codename: Option<String>,
    pub packages: u32,
    pub cores: u32,
    pub threads: u32,
    pub core_split: Option<String>,
    pub base_mhz: Option<u32>,
    pub max_mhz: Option<u32>,
    pub bus_mhz: Option<u32>,
    pub socket: Option<String>,
    pub caches: Vec<CacheInfo>,
    pub instructions: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardInfo {
    pub maker: Option<String>,
    pub model: Option<String>,
    pub revision: Option<String>,
    pub system_maker: Option<String>,
    pub system_model: Option<String>,
    pub bios_vendor: Option<String>,
    pub bios_version: Option<String>,
    pub bios_date: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryModule {
    pub slot: Option<String>,
    pub bank: Option<String>,
    pub size_mb: u64,
    pub kind: Option<String>,
    pub speed_mts: Option<u32>,
    pub configured_mts: Option<u32>,
    pub maker: Option<String>,
    pub part_number: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryInfo {
    pub total_mb: u64,
    pub slots: Option<u32>,
    pub modules: Vec<MemoryModule>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub index: u32,
    pub name: String,
    pub vendor: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub subsys_id: u32,
    pub revision: u32,
    pub vram_mb: u64,
    pub shared_mb: u64,
    pub driver_version: Option<String>,
    pub driver_date: Option<String>,
    pub driver_provider: Option<String>,
    pub location: Option<String>,
    pub pci_bus: Option<u32>,
    pub link: Option<String>,
    pub max_link: Option<String>,
    /// The graphics part of the processor, not a card.
    pub integrated: bool,
    pub luid: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SensorState {
    /// PawnIO is installed but Akmē does not run as administrator.
    NotAdmin,
    /// PawnIO is not installed.
    NoDriver,
    /// The module file is missing from this copy of Akmē.
    NoModule,
    /// No module covers this processor.
    Unsupported,
    Ready,
    Error,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SensorStatus {
    pub state: SensorState,
    pub detail: Option<String>,
    pub source: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareReport {
    pub cpu: CpuInfo,
    pub board: BoardInfo,
    pub memory: MemoryInfo,
    pub gpus: Vec<GpuInfo>,
    pub admin: bool,
    pub pawnio: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadLive {
    pub load: Option<f32>,
    pub mhz: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedValue {
    pub name: String,
    pub value: f32,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuLive {
    pub load: Option<f32>,
    pub mhz: Option<f32>,
    pub threads: Vec<ThreadLive>,
    pub package_temp: Option<f32>,
    pub die_temps: Vec<NamedValue>,
    /// Per core, in core order. Empty when the chip has no per core sensor.
    pub core_temps: Vec<Option<f32>>,
    pub core_volts: Vec<Option<f32>>,
    pub package_watts: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuLive {
    pub luid: String,
    pub load: Option<f32>,
    pub vram_used_mb: Option<u64>,
    pub core_mhz: Option<f32>,
    pub memory_mhz: Option<f32>,
    pub temp: Option<f32>,
    pub hotspot: Option<f32>,
    pub memory_temp: Option<f32>,
    pub fan_rpm: Option<f32>,
    pub fan_percent: Option<f32>,
    pub power_w: Option<f32>,
    pub volts: Option<f32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveReading {
    pub cpu: CpuLive,
    pub gpus: Vec<GpuLive>,
    pub sensors: SensorStatus,
}

pub(crate) fn is_admin() -> bool {
    unsafe { windows::Win32::UI::Shell::IsUserAnAdmin().as_bool() }
}

fn total_memory_mb() -> u64 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m).map_or(0, |_| m.ullTotalPhys / (1024 * 1024)) }
}

/// What is inside the PC. Takes a fraction of a second: run it off the interface thread.
pub fn report() -> Result<HardwareReport, String> {
    let raw = smbios::read();
    let table = smbios::parse(&raw);
    let mut cpu = cpu::info();
    let (socket, bus, max) = smbios::processor(&table);
    cpu.socket = socket;
    cpu.bus_mhz = bus;
    cpu.max_mhz = max;
    let (modules, slots) = smbios::memory(&table);
    let installed: u64 = modules.iter().map(|m| m.size_mb).sum();
    let memory = MemoryInfo { total_mb: if installed > 0 { installed } else { total_memory_mb() }, slots, modules };
    Ok(HardwareReport {
        cpu,
        board: smbios::board(&table),
        memory,
        gpus: gpus::list(),
        admin: is_admin(),
        pawnio: pawnio::PawnIo::installed(),
    })
}

static LIVE: Mutex<Option<live::Live>> = Mutex::new(None);

/// One live reading. The first call opens the counters and sensors; `stop` closes them.
pub fn live(modules: Option<PathBuf>) -> Result<LiveReading, String> {
    let mut guard = LIVE.lock().map_err(|_| "The live readings stopped.".to_string())?;
    let state = guard.get_or_insert_with(|| live::Live::start(modules.as_deref(), is_admin()));
    Ok(state.read())
}

pub fn stop() {
    if let Ok(mut guard) = LIVE.lock() {
        *guard = None;
    }
}

/// The PawnIO installer shipped with Akmē (2.2.0, from github.com/namazso/PawnIO.Setup).
const PAWNIO_SETUP: &str = "PawnIO_setup.exe";
const PAWNIO_SETUP_SHA256: &str = "1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032";

/// Whether the PawnIO driver is on this PC.
pub fn pawnio_installed() -> bool {
    pawnio::PawnIo::installed()
}

/// Installs PawnIO with the installer shipped in `modules`, silently. Windows asks for
/// administrator first unless Akmē already has it. Blocks until the installer is done.
pub fn install_pawnio(modules: Option<PathBuf>) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

    if pawnio_installed() {
        return Ok(());
    }
    let setup = modules.map(|d| d.join(PAWNIO_SETUP)).filter(|p| p.is_file()).ok_or("This copy of Akmē has no PawnIO installer.")?;
    let bytes = std::fs::read(&setup).map_err(|e| e.to_string())?;
    let hash: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if hash != PAWNIO_SETUP_SHA256 {
        return Err("The PawnIO installer shipped with Akmē is damaged. Reinstall Akmē.".into());
    }

    let file = HSTRING::from(setup.as_os_str());
    let args = w!("-install -silent");
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: args,
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    if let Err(e) = unsafe { ShellExecuteExW(&mut info) } {
        return Err(if e.code() == ERROR_CANCELLED.to_hresult() {
            "Windows did not get permission to install PawnIO.".into()
        } else {
            format!("The PawnIO installer did not start ({}).", e.message())
        });
    }
    if info.hProcess.is_invalid() {
        return Err("The PawnIO installer did not start.".into());
    }
    let mut code = 1u32;
    unsafe {
        let _ = WaitForSingleObject(info.hProcess, 120_000);
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
    }
    if !pawnio_installed() {
        return Err(format!("PawnIO did not install (installer code {code})."));
    }
    // Sensors and fans opened without the driver: open them again on their next reading.
    stop();
    super::fans::reopen();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_are_camel_case() {
        assert_eq!(serde_json::to_string(&SensorState::NotAdmin).unwrap(), "\"notAdmin\"");
        assert_eq!(serde_json::to_string(&SensorState::NoDriver).unwrap(), "\"noDriver\"");
    }

    /// Reads this PC: `cargo test hardware::tests::reports_this_pc -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn reports_this_pc() {
        println!("{:#?}", report().unwrap());
    }
}
