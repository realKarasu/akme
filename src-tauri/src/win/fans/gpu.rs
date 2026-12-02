//! Graphics card fans: NVIDIA through NVAPI's fan cooler calls, AMD through ADL Overdrive 5.
//! Every card gets its fan given back to the driver when Akmē lets go of it.

use crate::win::adl::AdlLib;
use crate::win::hardware::{GpuInfo, GpuLive};
use std::ffi::c_void;
use std::sync::Arc;
use windows::core::{s, w};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

const ID_INITIALIZE: u32 = 0x0150_E828;
const ID_ENUM_PHYSICAL_GPUS: u32 = 0xE5AC_921F;
const ID_FAN_COOLERS_STATUS: u32 = 0x35AE_D5E8;
const ID_FAN_COOLERS_CONTROL: u32 = 0x814B_209F;
const ID_FAN_COOLERS_SET_CONTROL: u32 = 0xA589_71A5;
const MAX_COOLERS: usize = 32;
const MODE_AUTO: u32 = 0;
const MODE_MANUAL: u32 = 1;

type QueryInterface = unsafe extern "C" fn(u32) -> *mut c_void;
type NvInitialize = unsafe extern "C" fn() -> i32;
type NvEnumGpus = unsafe extern "C" fn(*mut [*mut c_void; 64], *mut u32) -> i32;
type NvGetStatus = unsafe extern "C" fn(*mut c_void, *mut CoolerStatus) -> i32;
type NvGetControl = unsafe extern "C" fn(*mut c_void, *mut CoolerControl) -> i32;
type NvSetControl = unsafe extern "C" fn(*mut c_void, *mut CoolerControl) -> i32;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct StatusEntry {
    id: u32,
    rpm: u32,
    min_level: u32,
    max_level: u32,
    level: u32,
    reserved: [u32; 8],
}

/// NV_GPU_FAN_COOLERS_STATUS version 1.
#[repr(C)]
#[derive(Clone, Copy)]
struct CoolerStatus {
    version: u32,
    count: u32,
    reserved: [u64; 4],
    entries: [StatusEntry; MAX_COOLERS],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ControlEntry {
    id: u32,
    level: u32,
    mode: u32,
    reserved: [u32; 8],
}

/// NV_GPU_FAN_COOLERS_CONTROL version 1.
#[repr(C)]
#[derive(Clone, Copy)]
struct CoolerControl {
    version: u32,
    reserved: u32,
    count: u32,
    reserved2: [u32; 8],
    entries: [ControlEntry; MAX_COOLERS],
}

fn version_of<T>() -> u32 {
    std::mem::size_of::<T>() as u32 | (1 << 16)
}

/// The fan cooler calls of the only NVIDIA card. The DLL stays loaded for the life of Akmē.
pub struct NvFans {
    gpu: *mut c_void,
    status: NvGetStatus,
    control: NvGetControl,
    set: NvSetControl,
}

// The handle is only used behind the fan controller's mutex.
unsafe impl Send for NvFans {}

impl NvFans {
    pub fn load() -> Option<NvFans> {
        unsafe {
            let lib = LoadLibraryExW(w!("nvapi64.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let qi: QueryInterface = std::mem::transmute(GetProcAddress(lib, s!("nvapi_QueryInterface"))?);
            let get = |id: u32| {
                let p = qi(id);
                (!p.is_null()).then_some(p)
            };
            let init: NvInitialize = std::mem::transmute(get(ID_INITIALIZE)?);
            if init() != 0 {
                return None;
            }
            let enum_gpus: NvEnumGpus = std::mem::transmute(get(ID_ENUM_PHYSICAL_GPUS)?);
            let fans = NvFans {
                gpu: std::ptr::null_mut(),
                status: std::mem::transmute::<*mut c_void, NvGetStatus>(get(ID_FAN_COOLERS_STATUS)?),
                control: std::mem::transmute::<*mut c_void, NvGetControl>(get(ID_FAN_COOLERS_CONTROL)?),
                set: std::mem::transmute::<*mut c_void, NvSetControl>(get(ID_FAN_COOLERS_SET_CONTROL)?),
            };
            let mut gpus = [std::ptr::null_mut::<c_void>(); 64];
            let mut n = 0u32;
            if enum_gpus(&mut gpus, &mut n) != 0 || n == 0 || gpus[0].is_null() {
                return None;
            }
            let fans = NvFans { gpu: gpus[0], ..fans };
            fans.read().map(|_| fans)
        }
    }

    /// (RPM, level in percent) of the first cooler.
    pub fn read(&self) -> Option<(f32, f32)> {
        let mut s = CoolerStatus {
            version: version_of::<CoolerStatus>(),
            count: 0,
            reserved: [0; 4],
            entries: [StatusEntry::default(); MAX_COOLERS],
        };
        if unsafe { (self.status)(self.gpu, &mut s) } != 0 || s.count == 0 {
            return None;
        }
        let e = s.entries[0];
        Some((e.rpm as f32, e.level as f32))
    }

    fn get_control(&self) -> Option<CoolerControl> {
        let mut c = CoolerControl {
            version: version_of::<CoolerControl>(),
            reserved: 0,
            count: 0,
            reserved2: [0; 8],
            entries: [ControlEntry::default(); MAX_COOLERS],
        };
        (unsafe { (self.control)(self.gpu, &mut c) } == 0 && c.count > 0).then_some(c)
    }

    /// Every cooler to one level, or back to the driver with None.
    pub fn apply(&self, level: Option<u32>) -> bool {
        let Some(mut c) = self.get_control() else { return false };
        let n = (c.count as usize).min(MAX_COOLERS);
        for e in &mut c.entries[..n] {
            match level {
                Some(l) => {
                    e.mode = MODE_MANUAL;
                    e.level = l.min(100);
                }
                None => {
                    e.mode = MODE_AUTO;
                    e.level = 0;
                }
            }
        }
        c.version = version_of::<CoolerControl>();
        unsafe { (self.set)(self.gpu, &mut c) == 0 }
    }
}

enum Kind {
    Nvidia(NvFans),
    Amd {
        lib: Arc<AdlLib>,
        adapter: i32,
        writable: bool,
    },
    /// Akmē sees the card and its fan through the live readings, but cannot set it.
    ReadOnly,
}

/// One graphics card's fan.
pub struct GpuFan {
    pub luid: String,
    pub name: String,
    kind: Kind,
    /// Set while Akmē drives the fan.
    manual: bool,
    pub note: Option<String>,
}

/// The card's fan, ready to read and, where the driver allows it, to set.
pub fn open(gpus: &[GpuInfo]) -> Vec<GpuFan> {
    let mut out = Vec::new();
    let nvidia: Vec<&GpuInfo> = gpus.iter().filter(|g| g.vendor_id == 0x10DE).collect();
    for g in &nvidia {
        // NVAPI's first card is only trusted to be this one when there is exactly one.
        let nv = if nvidia.len() == 1 { NvFans::load() } else { None };
        let (kind, note) = match nv {
            Some(nv) => (Kind::Nvidia(nv), None),
            None => (Kind::ReadOnly, Some("The NVIDIA driver did not open its fan controls for Akmē.".to_string())),
        };
        out.push(GpuFan { luid: g.luid.clone(), name: g.name.clone(), kind, manual: false, note });
    }
    let amd: Vec<&GpuInfo> = gpus.iter().filter(|g| g.vendor_id == 0x1002).collect();
    if !amd.is_empty() {
        let lib = AdlLib::load();
        let adapters = lib.as_ref().map(|l| l.present_adapters()).unwrap_or_default();
        for g in amd {
            let found = lib.as_ref().and_then(|l| adapters.iter().find(|a| Some(a.bus as u32) == g.pci_bus).map(|a| (l.clone(), a.index)));
            let (kind, note) = match found {
                Some((lib, adapter)) => match lib.fan_caps(adapter) {
                    // Overdrive 7 and 8 cards (RDNA) take a fan curve, which Akmē does not write yet.
                    Some(c) if c.overdrive < 7 && c.percent_write => (Kind::Amd { lib, adapter, writable: true }, None),
                    _ => (
                        Kind::Amd { lib, adapter, writable: false },
                        Some("This card takes an Overdrive 8 fan curve, which Akmē does not write yet. Its fan is shown but left to the driver.".to_string()),
                    ),
                },
                None => (Kind::ReadOnly, Some("The AMD driver did not answer for this card.".to_string())),
            };
            out.push(GpuFan { luid: g.luid.clone(), name: g.name.clone(), kind, manual: false, note });
        }
    }
    out
}

impl GpuFan {
    pub fn writable(&self) -> bool {
        match &self.kind {
            Kind::Nvidia(_) => true,
            Kind::Amd { writable, .. } => *writable,
            Kind::ReadOnly => false,
        }
    }

    /// (RPM, percent), from the card itself when it says, else from the live readings.
    pub fn read(&self, live: Option<&GpuLive>) -> (Option<f32>, Option<f32>) {
        let (mut rpm, mut pct) = (live.and_then(|l| l.fan_rpm), live.and_then(|l| l.fan_percent));
        match &self.kind {
            Kind::Nvidia(nv) => {
                if let Some((r, l)) = nv.read() {
                    rpm = Some(r);
                    pct = Some(l);
                }
            }
            Kind::Amd { lib, adapter, .. } => {
                rpm = rpm.or_else(|| lib.fan_rpm(*adapter).map(|v| v as f32));
                pct = pct.or_else(|| lib.fan_percent(*adapter).map(|v| v as f32));
            }
            Kind::ReadOnly => {}
        }
        (rpm, pct)
    }

    pub fn set(&mut self, percent: f32) -> Result<(), String> {
        let p = percent.clamp(0.0, 100.0).round() as u32;
        let ok = match &self.kind {
            Kind::Nvidia(nv) => nv.apply(Some(p)),
            Kind::Amd { lib, adapter, writable: true } => lib.set_fan_percent(*adapter, p as i32),
            _ => return Err("Akmē only reads this card's fan.".into()),
        };
        if ok {
            self.manual = true;
            Ok(())
        } else {
            Err("The driver did not take the new fan speed.".into())
        }
    }

    /// Gives the fan back to the driver. Does nothing when Akmē never set it.
    pub fn restore(&mut self) {
        if !self.manual {
            return;
        }
        match &self.kind {
            Kind::Nvidia(nv) => {
                nv.apply(None);
            }
            Kind::Amd { lib, adapter, .. } => {
                lib.fan_to_default(*adapter);
            }
            Kind::ReadOnly => {}
        }
        self.manual = false;
    }
}

impl Drop for GpuFan {
    fn drop(&mut self) {
        self.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvapi_struct_sizes_match_the_sdk() {
        assert_eq!(std::mem::size_of::<StatusEntry>(), 52);
        assert_eq!(std::mem::size_of::<CoolerStatus>(), 1704);
        assert_eq!(std::mem::size_of::<ControlEntry>(), 44);
        assert_eq!(std::mem::size_of::<CoolerControl>(), 1452);
        assert_eq!(version_of::<CoolerStatus>(), 1704 | (1 << 16));
    }
}
