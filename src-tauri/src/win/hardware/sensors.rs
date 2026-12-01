//! Processor temperatures, voltages and power, read through PawnIO. The maths follows
//! LibreHardwareMonitor (Amd17Cpu.cs and IntelCpu.cs). Only register reads: nothing is written.

use super::cpu::{Core, Signature};
use super::pawnio::{OpenError, PawnIo};
use super::{SensorState, SensorStatus};
use std::path::Path;
use std::time::Instant;
use windows::Win32::System::SystemInformation::GROUP_AFFINITY;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadGroupAffinity};

/// What one reading gives. Empty lists and None mean the chip does not say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CpuSensorReading {
    pub package_temp: Option<f32>,
    pub die_temps: Vec<(String, f32)>,
    pub core_temps: Vec<Option<f32>>,
    pub core_volts: Vec<Option<f32>>,
    pub package_watts: Option<f32>,
}

/// A source of processor sensors. The page only knows this trait.
pub trait CpuSensors: Send {
    fn read(&mut self) -> CpuSensorReading;
    fn source(&self) -> String;
}

// AMD Zen registers.
const SMN_THM_TCON_CUR_TMP: u32 = 0x0005_9800;
const MSR_PWR_UNIT: u32 = 0xC001_0299;
const MSR_PKG_ENERGY: u32 = 0xC001_029B;
const MSR_HW_PSTATE_STATUS: u32 = 0xC001_0293;

// Intel registers.
const IA32_PERF_STATUS: u32 = 0x198;
const IA32_THERM_STATUS: u32 = 0x19C;
const MSR_TEMPERATURE_TARGET: u32 = 0x1A2;
const IA32_PACKAGE_THERM_STATUS: u32 = 0x1B1;
const MSR_RAPL_POWER_UNIT: u32 = 0x606;
const MSR_PKG_ENERGY_STATUS: u32 = 0x611;

/// Tctl in degrees from SMN THM_TCON_CUR_TMP. Some chips add 49 degrees to the raw value.
pub fn amd_tctl(raw: u32) -> f32 {
    let t = ((raw >> 21) * 125) as f32 * 0.001;
    if raw & 0x80000 != 0 || raw & 0x30000 == 0x30000 {
        t - 49.0
    } else {
        t
    }
}

/// Early Ryzen report Tctl above the die temperature: the offset AMD published.
pub fn amd_tctl_offset(name: &str) -> f32 {
    let n = name.to_ascii_uppercase();
    if ["1600X", "1700X", "1800X"].iter().any(|m| n.contains(m)) {
        20.0
    } else if n.contains("THREADRIPPER") && (n.contains(" 19") || n.contains(" 29")) {
        27.0
    } else if n.contains("2700X") {
        10.0
    } else {
        0.0
    }
}

/// Where the per-die (CCD) temperatures are, for the chips LibreHardwareMonitor reads:
/// (first register, number of dies, valid bit).
pub fn amd_ccd_layout(s: Signature) -> Option<(u32, u32, u32)> {
    match (s.family, s.model) {
        (0x17, 0x31) | (0x17, 0x71) | (0x19, 0x21) => Some((0x0005_9954, 8, 0)),
        (0x19, 0x61) | (0x1A, 0x44) => Some((0x0005_9B08, 8, 0)),
        (0x1A, m) if m <= 0x1F => Some((0x0005_99F0, 16, 0x800)),
        _ => None,
    }
}

/// One die's temperature, None when the die is absent.
pub fn amd_ccd_temp(raw: u32, valid_bit: u32) -> Option<f32> {
    let present = if valid_bit != 0 { raw & valid_bit != 0 } else { raw & 0xFFF > 0 };
    let t = (raw & 0xFFF) as f32 * 0.125 - 305.0;
    (present && t > 0.0 && t < 125.0).then_some(t)
}

/// Core voltage the processor asks for (VID), from HW_PSTATE_STATUS.
pub fn amd_vid(msr: u64) -> Option<f32> {
    let vid = ((msr >> 14) & 0xFF) as f32;
    let v = 1.55 - 0.00625 * vid;
    (v > 0.2 && v < 2.0).then_some(v)
}

/// Joules per count of the energy registers, from the power unit register (AMD and Intel).
pub fn energy_unit(pwr_unit: u64) -> f64 {
    0.5f64.powi(((pwr_unit >> 8) & 0x1F) as i32)
}

/// Watts between two readings of a 32-bit energy counter that wraps.
pub fn watts(prev: u32, now: u32, unit: f64, secs: f64) -> Option<f32> {
    if secs <= 0.05 {
        return None;
    }
    let w = f64::from(now.wrapping_sub(prev)) * unit / secs;
    (0.0..2000.0).contains(&w).then_some(w as f32)
}

/// TjMax from MSR_TEMPERATURE_TARGET; 100 when the field is empty.
pub fn intel_tjmax(msr: u64) -> f32 {
    match (msr >> 16) & 0xFF {
        0 => 100.0,
        t => t as f32,
    }
}

/// A thermal status register (core or package) as degrees, None when its reading is not valid.
pub fn intel_temp(tjmax: f32, status: u64) -> Option<f32> {
    if status & 0x8000_0000 == 0 {
        return None;
    }
    let below = ((status >> 16) & 0x7F) as f32;
    Some(tjmax - below)
}

/// Core voltage from IA32_PERF_STATUS bits 47:32, when the chip fills them.
pub fn intel_vid(msr: u64) -> Option<f32> {
    let v = ((msr >> 32) & 0xFFFF) as f32 / 8192.0;
    (v > 0.2 && v < 2.0).then_some(v)
}

/// Runs `f` on one logical processor, then puts the thread back where it was.
fn on_thread<T>(at: GROUP_AFFINITY, f: impl FnOnce() -> T) -> T {
    let mut before = GROUP_AFFINITY::default();
    let moved = unsafe { SetThreadGroupAffinity(GetCurrentThread(), &at, Some(&mut before)) }.as_bool();
    let out = f();
    if moved {
        unsafe {
            let _ = SetThreadGroupAffinity(GetCurrentThread(), &before, None);
        }
    }
    out
}

/// Package energy and when it was read, for the next power reading.
struct Energy {
    unit: f64,
    msr: u32,
    last: Option<(u32, Instant)>,
}

impl Energy {
    fn new(io: &PawnIo, unit_msr: u32, msr: u32) -> Option<Energy> {
        let unit = energy_unit(io.read_msr(unit_msr)?);
        Some(Energy { unit, msr, last: None })
    }

    fn watts(&mut self, io: &PawnIo) -> Option<f32> {
        let now = io.read_msr(self.msr)? as u32;
        let t = Instant::now();
        let w = self.last.and_then(|(prev, at)| watts(prev, now, self.unit, t.duration_since(at).as_secs_f64()));
        self.last = Some((now, t));
        w
    }
}

pub struct AmdZen {
    io: PawnIo,
    tctl_offset: f32,
    ccd: Option<(u32, u32, u32)>,
    cores: Vec<Core>,
    energy: Option<Energy>,
}

impl CpuSensors for AmdZen {
    fn read(&mut self) -> CpuSensorReading {
        let io = &self.io;
        let package_temp =
            io.read_smn(SMN_THM_TCON_CUR_TMP).map(|raw| amd_tctl(raw) - self.tctl_offset).filter(|t| (0.0..125.0).contains(t));
        let mut die_temps = Vec::new();
        if let Some((base, count, valid)) = self.ccd {
            for i in 0..count {
                if let Some(t) = io.read_smn(base + i * 4).and_then(|raw| amd_ccd_temp(raw, valid)) {
                    die_temps.push((format!("CCD{}", i + 1), t));
                }
            }
        }
        let core_volts =
            self.cores.iter().map(|c| on_thread(c.first_thread(), || io.read_msr(MSR_HW_PSTATE_STATUS).and_then(amd_vid))).collect();
        let package_watts = self.energy.as_mut().and_then(|e| e.watts(io));
        CpuSensorReading { package_temp, die_temps, core_temps: Vec::new(), core_volts, package_watts }
    }

    fn source(&self) -> String {
        "PawnIO, AMDFamily17 module".into()
    }
}

pub struct Intel {
    io: PawnIo,
    tjmax: f32,
    cores: Vec<Core>,
    energy: Option<Energy>,
}

impl CpuSensors for Intel {
    fn read(&mut self) -> CpuSensorReading {
        let io = &self.io;
        let package_temp = io.read_msr(IA32_PACKAGE_THERM_STATUS).and_then(|s| intel_temp(self.tjmax, s));
        let mut core_temps = Vec::new();
        let mut core_volts = Vec::new();
        for c in &self.cores {
            let (t, v) = on_thread(c.first_thread(), || {
                (io.read_msr(IA32_THERM_STATUS).and_then(|s| intel_temp(self.tjmax, s)), io.read_msr(IA32_PERF_STATUS).and_then(intel_vid))
            });
            core_temps.push(t);
            core_volts.push(v);
        }
        let package_watts = self.energy.as_mut().and_then(|e| e.watts(io));
        CpuSensorReading { package_temp, die_temps: Vec::new(), core_temps, core_volts, package_watts }
    }

    fn source(&self) -> String {
        "PawnIO, IntelMSR module".into()
    }
}

fn status(state: SensorState, detail: impl Into<String>) -> SensorStatus {
    let detail = detail.into();
    SensorStatus { state, detail: (!detail.is_empty()).then_some(detail), source: None }
}

/// The module file for this processor, None when no module covers it.
pub fn module_for(vendor: &str, s: Signature) -> Option<&'static str> {
    match vendor {
        "AuthenticAMD" if matches!(s.family, 0x17 | 0x19 | 0x1A) => Some("AMDFamily17.bin"),
        "GenuineIntel" => Some("IntelMSR.bin"),
        _ => None,
    }
}

/// Opens the sensors for this processor, or says why it cannot.
pub fn open(modules: Option<&Path>, admin: bool) -> Result<Box<dyn CpuSensors>, SensorStatus> {
    let (vendor, brand, sig, _) = super::cpu::cpuid();
    let Some(file) = module_for(&vendor, sig) else {
        return Err(status(SensorState::Unsupported, "Akmē reads processor sensors on AMD Ryzen (Zen and later) and Intel Core."));
    };
    if !PawnIo::installed() && !admin {
        return Err(status(SensorState::NoDriver, ""));
    }
    let blob = modules.map(|d| d.join(file)).and_then(|p| std::fs::read(p).ok());
    let Some(blob) = blob else {
        return Err(status(SensorState::NoModule, format!("{file} is missing from this copy of Akmē.")));
    };
    let io = match PawnIo::open() {
        Ok(io) => io,
        Err(OpenError::Denied) => return Err(status(SensorState::NotAdmin, "")),
        Err(OpenError::Missing) => return Err(status(if admin { SensorState::NoDriver } else { SensorState::NotAdmin }, "")),
        Err(OpenError::Other(e)) => return Err(status(SensorState::Error, e)),
    };
    if let Err(e) = io.load(&blob) {
        return Err(status(SensorState::Unsupported, format!("PawnIO refused the module for this processor ({}).", e.trim())));
    }
    let cores = super::cpu::topology().cores;
    let sensors: Box<dyn CpuSensors> = if vendor == "AuthenticAMD" {
        let energy = Energy::new(&io, MSR_PWR_UNIT, MSR_PKG_ENERGY);
        Box::new(AmdZen { tctl_offset: amd_tctl_offset(&brand), ccd: amd_ccd_layout(sig), cores, energy, io })
    } else {
        let tjmax = io.read_msr(MSR_TEMPERATURE_TARGET).map_or(100.0, intel_tjmax);
        let energy = Energy::new(&io, MSR_RAPL_POWER_UNIT, MSR_PKG_ENERGY_STATUS);
        Box::new(Intel { tjmax, cores, energy, io })
    };
    Ok(sensors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amd_tctl_reads_the_top_bits() {
        // 160 counts of 0.125 degrees.
        assert!((amd_tctl(160 << 21) - 20.0).abs() < 0.001);
        // 50.125 degrees.
        assert!((amd_tctl(401 << 21) - 50.125).abs() < 0.001);
        // The range flag subtracts 49.
        assert!((amd_tctl((800 << 21) | 0x80000) - 51.0).abs() < 0.001);
        assert!((amd_tctl((800 << 21) | 0x30000) - 51.0).abs() < 0.001);
    }

    #[test]
    fn amd_offsets_follow_the_name() {
        assert_eq!(amd_tctl_offset("AMD Ryzen 7 1700X Eight-Core Processor"), 20.0);
        assert_eq!(amd_tctl_offset("AMD Ryzen 7 2700X Eight-Core Processor"), 10.0);
        assert_eq!(amd_tctl_offset("AMD Ryzen Threadripper 2950X 16-Core Processor"), 27.0);
        assert_eq!(amd_tctl_offset("AMD Ryzen 7 9800X3D 8-Core Processor"), 0.0);
    }

    #[test]
    fn amd_ccd_temperatures() {
        let s = |family, model| Signature { family, model, stepping: 0 };
        assert_eq!(amd_ccd_layout(s(0x1A, 0x44)), Some((0x59B08, 8, 0)));
        assert_eq!(amd_ccd_layout(s(0x19, 0x21)), Some((0x59954, 8, 0)));
        assert_eq!(amd_ccd_layout(s(0x1A, 0x02)), Some((0x599F0, 16, 0x800)));
        assert_eq!(amd_ccd_layout(s(0x1A, 0x24)), None);
        assert_eq!(amd_ccd_layout(s(0x17, 0x08)), None);
        // (2840 * 0.125) - 305 = 50.
        assert_eq!(amd_ccd_temp(2840, 0), Some(50.0));
        assert_eq!(amd_ccd_temp(0, 0), None);
        assert_eq!(amd_ccd_temp(2840, 0x800), Some(50.0));
        assert_eq!(amd_ccd_temp(0x700, 0x800), None);
    }

    #[test]
    fn amd_vid_from_pstate_status() {
        // VID 0x28 = 40: 1.55 - 0.25 = 1.30 V.
        let v = amd_vid(40 << 14).unwrap();
        assert!((v - 1.30).abs() < 0.0001);
        assert_eq!(amd_vid(0xFF << 14), None);
    }

    #[test]
    fn energy_and_watts() {
        assert_eq!(energy_unit(0x000A_1003), 0.5f64.powi(16));
        let unit = 0.5f64.powi(16);
        // 65536 counts in one second is one joule: one watt.
        assert!((watts(0, 65536, unit, 1.0).unwrap() - 1.0).abs() < 0.0001);
        // The counter wraps.
        assert!((watts(u32::MAX - 65535, 0, unit, 1.0).unwrap() - 1.0).abs() < 0.0001);
        assert_eq!(watts(0, 10, unit, 0.0), None);
    }

    #[test]
    fn intel_formulas() {
        assert_eq!(intel_tjmax(100 << 16), 100.0);
        assert_eq!(intel_tjmax(0), 100.0);
        assert_eq!(intel_tjmax(95 << 16), 95.0);
        assert_eq!(intel_temp(100.0, 0x8000_0000 | (35 << 16)), Some(65.0));
        assert_eq!(intel_temp(100.0, 35 << 16), None);
        let v = intel_vid(0x2400u64 << 32).unwrap();
        assert!((v - 1.125).abs() < 0.0001);
        assert_eq!(intel_vid(0), None);
    }

    #[test]
    fn modules_by_vendor() {
        let s = |family| Signature { family, model: 0, stepping: 0 };
        assert_eq!(module_for("AuthenticAMD", s(0x19)), Some("AMDFamily17.bin"));
        assert_eq!(module_for("AuthenticAMD", s(0x15)), None);
        assert_eq!(module_for("GenuineIntel", s(6)), Some("IntelMSR.bin"));
        assert_eq!(module_for("CentaurHauls", s(6)), None);
    }
}
