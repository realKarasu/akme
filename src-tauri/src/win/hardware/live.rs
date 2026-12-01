//! Live values, read about once a second while the page is open: processor load and clocks
//! and graphics load from the counters of Windows, card sensors from the AMD and NVIDIA
//! drivers, and the processor sensors through PawnIO when it is there.

use super::sensors::{self, CpuSensors};
use super::{CpuLive, GpuInfo, GpuLive, LiveReading, NamedValue, SensorState, SensorStatus, ThreadLive};
use crate::win::adl::AdlLib;
use crate::win::nvapi::NvThermo;
use crate::win::sysmon::busiest_engine;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT,
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};

const PDH_MORE_DATA: u32 = 0x8000_07D2;
/// Lets "% Processor Utility" pass 100 so boosted cores are not cut (clamped later).
const PDH_FMT_NOCAP100: PDH_FMT = PDH_FMT(0x8000);

/// One query with several counters, each read as every instance with its value.
struct Query {
    query: PDH_HQUERY,
    counters: Vec<Option<PDH_HCOUNTER>>,
}

// A query handle is only used behind the page's mutex.
unsafe impl Send for Query {}

impl Query {
    fn open(paths: &[&str]) -> Option<Query> {
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }
            let counters: Vec<Option<PDH_HCOUNTER>> = paths
                .iter()
                .map(|p| {
                    let mut c = PDH_HCOUNTER::default();
                    (PdhAddEnglishCounterW(query, &HSTRING::from(*p), 0, &mut c) == 0).then_some(c)
                })
                .collect();
            let q = Query { query, counters };
            if q.counters.iter().all(Option::is_none) {
                return None;
            }
            // Rates are measured between two readings: this is the first.
            let _ = PdhCollectQueryData(query);
            Some(q)
        }
    }

    fn collect(&self) -> bool {
        unsafe { PdhCollectQueryData(self.query) == 0 }
    }

    fn values(&self, i: usize) -> Vec<(String, f64)> {
        let Some(Some(counter)) = self.counters.get(i).copied() else { return Vec::new() };
        let fmt = PDH_FMT(PDH_FMT_DOUBLE.0 | PDH_FMT_NOCAP100.0);
        unsafe {
            let (mut bytes, mut count) = (0u32, 0u32);
            if PdhGetFormattedCounterArrayW(counter, fmt, &mut bytes, &mut count, None) != PDH_MORE_DATA || bytes == 0 {
                return Vec::new();
            }
            let mut buf = vec![0u64; (bytes as usize).div_ceil(8)];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(counter, fmt, &mut bytes, &mut count, Some(items)) != 0 {
                return Vec::new();
            }
            std::slice::from_raw_parts(items, count as usize)
                .iter()
                .filter(|i| i.FmtValue.CStatus == 0 && !i.szName.is_null())
                .map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue))
                .collect()
        }
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        unsafe {
            let _ = PdhCloseQuery(self.query);
        }
    }
}

/// "group,number" of a processor instance. Totals ("_Total", "0,_Total") give None.
pub fn processor_instance(name: &str) -> Option<(u32, u32)> {
    let (g, n) = name.split_once(',')?;
    Some((g.trim().parse().ok()?, n.trim().parse().ok()?))
}

/// The total and each logical processor, in order, from the three processor counters:
/// utility (load as Task Manager shows it), frequency and performance (percent of base).
pub fn cpu_rows(util: &[(String, f64)], freq: &[(String, f64)], perf: &[(String, f64)]) -> (ThreadLive, Vec<ThreadLive>) {
    let find = |list: &[(String, f64)], name: &str| list.iter().find(|(n, _)| n == name).map(|(_, v)| *v);
    let mhz = |name: &str| {
        let f = find(freq, name)?;
        let p = find(perf, name).unwrap_or(100.0);
        (f > 0.0).then(|| (f * p / 100.0) as f32)
    };
    let load = |name: &str| find(util, name).map(|v| v.clamp(0.0, 100.0) as f32);
    let mut names: Vec<(u32, u32, &str)> =
        util.iter().chain(freq).filter_map(|(n, _)| processor_instance(n).map(|(g, i)| (g, i, n.as_str()))).collect();
    names.sort_unstable();
    names.dedup_by_key(|x| (x.0, x.1));
    let threads = names.iter().map(|(_, _, n)| ThreadLive { load: load(n), mhz: mhz(n) }).collect::<Vec<_>>();
    let total_mhz = mhz("_Total").or_else(|| {
        let all: Vec<f32> = threads.iter().filter_map(|t| t.mhz).collect();
        (!all.is_empty()).then(|| all.iter().copied().fold(0.0, f32::max))
    });
    // The busiest core is what sets the clock people expect to see.
    let max_mhz = threads.iter().filter_map(|t| t.mhz).fold(None, |m: Option<f32>, v| Some(m.map_or(v, |m| m.max(v))));
    (ThreadLive { load: load("_Total"), mhz: max_mhz.or(total_mhz) }, threads)
}

/// The adapter LUID inside a graphics counter instance name, lower case.
pub fn luid_of(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let at = lower.find("luid_")?;
    let key = lower.get(at..at + 26)?;
    key.bytes().skip(5).all(|b| b.is_ascii_hexdigit() || b == b'x' || b == b'_').then(|| key.to_string())
}

/// Engine load per adapter, every program added up, as Task Manager shows it.
pub fn gpu_loads(engines: &[(String, f64)]) -> HashMap<String, f32> {
    let mut by: HashMap<String, Vec<(String, f64)>> = HashMap::new();
    for (n, v) in engines {
        if let Some(l) = luid_of(n) {
            by.entry(l).or_default().push((n.clone(), *v));
        }
    }
    by.into_iter().map(|(l, v)| (l, busiest_engine(&v))).collect()
}

/// Video memory in use per adapter, in MB.
pub fn gpu_memory(used: &[(String, f64)]) -> HashMap<String, u64> {
    let mut out: HashMap<String, u64> = HashMap::new();
    for (n, v) in used {
        if let Some(l) = luid_of(n) {
            let e = out.entry(l).or_default();
            *e = (*e).max((*v / (1024.0 * 1024.0)) as u64);
        }
    }
    out
}

// ADL_PMLOG sensors (adl_defines.h).
const PM_GFXCLK: usize = 1;
const PM_MEMCLK: usize = 2;
const PM_TEMP_EDGE: usize = 8;
const PM_TEMP_MEM: usize = 9;
const PM_FAN_RPM: usize = 14;
const PM_FAN_PCT: usize = 15;
const PM_GFX_VOLTAGE: usize = 21;
const PM_ASIC_POWER: usize = 23;
const PM_TEMP_HOTSPOT: usize = 27;
const PM_BOARD_POWER: usize = 73;

/// Fills the card values from an ADL sensor table. Values outside what a card can be are dropped.
/// On a processor's graphics the chip power is the whole processor's: not shown.
pub fn apply_pmlog(g: &mut GpuLive, s: &[[i32; 2]; 256], discrete: bool) {
    let get = |i: usize, lo: i32, hi: i32| {
        let [ok, v] = s[i];
        (ok != 0 && (lo..=hi).contains(&v)).then_some(v as f32)
    };
    g.core_mhz = get(PM_GFXCLK, 1, 10_000);
    g.memory_mhz = get(PM_MEMCLK, 1, 20_000);
    g.temp = get(PM_TEMP_EDGE, 1, 125);
    g.hotspot = get(PM_TEMP_HOTSPOT, 1, 125);
    g.memory_temp = get(PM_TEMP_MEM, 1, 125);
    g.fan_rpm = get(PM_FAN_RPM, 0, 10_000);
    g.fan_percent = get(PM_FAN_PCT, 0, 100);
    g.power_w = get(PM_BOARD_POWER, 1, 1_500).or_else(|| get(PM_ASIC_POWER, 1, 1_500).filter(|_| discrete));
    g.volts = get(PM_GFX_VOLTAGE, 100, 2_000).map(|mv| mv / 1000.0);
}

struct Nv(NvThermo);
// The NVIDIA handle is only used behind the page's mutex.
unsafe impl Send for Nv {}

/// Everything the page reads while it is open. Dropped when it closes.
pub struct Live {
    cpu: Option<Query>,
    gpu: Option<Query>,
    gpus: Vec<GpuInfo>,
    adl: Option<Arc<AdlLib>>,
    /// LUID and ADL adapter index of each AMD card.
    adl_map: Vec<(String, i32)>,
    nv: Option<(String, Nv)>,
    sensors: Result<Box<dyn CpuSensors>, SensorStatus>,
}

impl Live {
    pub fn start(modules: Option<&Path>, admin: bool) -> Live {
        let cpu = Query::open(&[
            r"\Processor Information(*)\% Processor Utility",
            r"\Processor Information(*)\Processor Frequency",
            r"\Processor Information(*)\% Processor Performance",
            r"\Processor Information(*)\% Processor Time",
        ]);
        let gpu = Query::open(&[r"\GPU Engine(*)\Utilization Percentage", r"\GPU Adapter Memory(*)\Dedicated Usage"]);
        let gpus = super::gpus::list();
        let adl = gpus.iter().any(|g| g.vendor_id == 0x1002).then(AdlLib::load).flatten();
        let mut adl_map = Vec::new();
        if let Some(lib) = &adl {
            let adapters = lib.present_adapters();
            for g in gpus.iter().filter(|g| g.vendor_id == 0x1002) {
                let hit = adapters.iter().filter(|a| Some(a.bus as u32) == g.pci_bus).find(|a| lib.pmlog(a.index).is_some());
                if let Some(a) = hit {
                    adl_map.push((g.luid.clone(), a.index));
                }
            }
        }
        // NVAPI reads its first card: only trusted when there is exactly one.
        let nvidia: Vec<&GpuInfo> = gpus.iter().filter(|g| g.vendor_id == 0x10DE).collect();
        let nv = match nvidia.as_slice() {
            [one] => NvThermo::load().map(|t| (one.luid.clone(), Nv(t))),
            _ => None,
        };
        let sensors = sensors::open(modules, admin);
        Live { cpu, gpu, gpus, adl, adl_map, nv, sensors }
    }

    pub fn read(&mut self) -> LiveReading {
        let mut cpu = CpuLive::default();
        if let Some(q) = self.cpu.as_ref().filter(|q| q.collect()) {
            let mut util = q.values(0);
            if util.is_empty() {
                util = q.values(3);
            }
            let (total, threads) = cpu_rows(&util, &q.values(1), &q.values(2));
            cpu.load = total.load;
            cpu.mhz = total.mhz;
            cpu.threads = threads;
        }
        let sensors = match &mut self.sensors {
            Ok(s) => {
                let r = s.read();
                cpu.package_temp = r.package_temp;
                cpu.die_temps = r.die_temps.into_iter().map(|(name, value)| NamedValue { name, value }).collect();
                cpu.core_temps = r.core_temps;
                cpu.core_volts = r.core_volts;
                cpu.package_watts = r.package_watts;
                SensorStatus { state: SensorState::Ready, detail: None, source: Some(s.source()) }
            }
            Err(status) => status.clone(),
        };
        let (loads, memory) = match self.gpu.as_ref().filter(|q| q.collect()) {
            Some(q) => (gpu_loads(&q.values(0)), gpu_memory(&q.values(1))),
            None => (HashMap::new(), HashMap::new()),
        };
        let gpus = self
            .gpus
            .iter()
            .map(|g| {
                let mut live = GpuLive {
                    luid: g.luid.clone(),
                    load: loads.get(&g.luid).copied(),
                    vram_used_mb: memory.get(&g.luid).copied(),
                    ..Default::default()
                };
                if let (Some(lib), Some((_, index))) = (&self.adl, self.adl_map.iter().find(|(l, _)| *l == g.luid)) {
                    if let Some(s) = lib.pmlog(*index) {
                        apply_pmlog(&mut live, &s, g.vram_mb >= 2048);
                    }
                }
                if let Some((_, nv)) = self.nv.as_ref().filter(|(l, _)| *l == g.luid) {
                    live.temp = nv.0.read();
                }
                live
            })
            .collect();
        LiveReading { cpu, gpus, sensors }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(list: &[(&str, f64)]) -> Vec<(String, f64)> {
        list.iter().map(|(n, x)| (n.to_string(), *x)).collect()
    }

    #[test]
    fn processor_instances() {
        assert_eq!(processor_instance("0,3"), Some((0, 3)));
        assert_eq!(processor_instance("1,12"), Some((1, 12)));
        assert_eq!(processor_instance("0,_Total"), None);
        assert_eq!(processor_instance("_Total"), None);
    }

    #[test]
    fn processor_rows_are_sorted_and_scaled() {
        let util = v(&[("_Total", 40.0), ("0,_Total", 40.0), ("0,10", 130.0), ("0,2", 20.0), ("0,0", 10.0)]);
        let freq = v(&[("_Total", 4000.0), ("0,0", 4000.0), ("0,2", 4000.0), ("0,10", 4000.0)]);
        let perf = v(&[("_Total", 110.0), ("0,0", 100.0), ("0,2", 125.0), ("0,10", 50.0)]);
        let (total, threads) = cpu_rows(&util, &freq, &perf);
        assert_eq!(total.load, Some(40.0));
        assert_eq!(total.mhz, Some(5000.0));
        assert_eq!(threads.len(), 3);
        assert_eq!(threads[0], ThreadLive { load: Some(10.0), mhz: Some(4000.0) });
        assert_eq!(threads[1].mhz, Some(5000.0));
        // Utility can pass 100 when a core boosts: shown as 100.
        assert_eq!(threads[2], ThreadLive { load: Some(100.0), mhz: Some(2000.0) });
    }

    #[test]
    fn graphics_counters_are_grouped_by_adapter() {
        let engines = v(&[
            ("pid_10_luid_0x00000000_0x0000D1B4_phys_0_eng_0_engtype_3D", 30.0),
            ("pid_11_luid_0x00000000_0x0000D1B4_phys_0_eng_0_engtype_3D", 25.0),
            ("pid_11_luid_0x00000000_0x0000D1B4_phys_0_eng_4_engtype_Copy", 70.0),
            ("pid_12_luid_0x00000000_0x0000E000_phys_0_eng_0_engtype_3D", 5.0),
        ]);
        let loads = gpu_loads(&engines);
        assert_eq!(loads.get("luid_0x00000000_0x0000d1b4"), Some(&70.0));
        assert_eq!(loads.get("luid_0x00000000_0x0000e000"), Some(&5.0));
        let mem = gpu_memory(&v(&[("luid_0x00000000_0x0000D1B4_phys_0", 2.0 * 1024.0 * 1024.0 * 1024.0)]));
        assert_eq!(mem.get("luid_0x00000000_0x0000d1b4"), Some(&2048));
        assert_eq!(luid_of("no luid here"), None);
        assert_eq!(luid_of("luid_0x0"), None);
    }

    #[test]
    fn adl_sensors() {
        let mut s = [[0i32; 2]; 256];
        s[PM_GFXCLK] = [1, 2500];
        s[PM_MEMCLK] = [1, 1250];
        s[PM_TEMP_EDGE] = [1, 54];
        s[PM_TEMP_HOTSPOT] = [1, 71];
        s[PM_FAN_PCT] = [1, 35];
        s[PM_ASIC_POWER] = [1, 310];
        s[PM_GFX_VOLTAGE] = [1, 1050];
        s[PM_TEMP_MEM] = [0, 60];
        s[PM_FAN_RPM] = [1, -5];
        let mut g = GpuLive::default();
        apply_pmlog(&mut g, &s, true);
        assert_eq!((g.core_mhz, g.memory_mhz, g.temp, g.hotspot), (Some(2500.0), Some(1250.0), Some(54.0), Some(71.0)));
        assert_eq!((g.fan_percent, g.power_w, g.volts), (Some(35.0), Some(310.0), Some(1.05)));
        assert_eq!((g.memory_temp, g.fan_rpm), (None, None));
        apply_pmlog(&mut g, &s, false);
        assert_eq!(g.power_w, None);
        s[PM_BOARD_POWER] = [1, 88];
        apply_pmlog(&mut g, &s, false);
        assert_eq!(g.power_w, Some(88.0));
    }

    /// Reads this PC twice: `cargo test hardware::live -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn reads_this_pc() {
        let mut live = Live::start(None, false);
        std::thread::sleep(std::time::Duration::from_millis(1000));
        println!("{:#?}", live.read());
        if let (Some(lib), Some((_, i))) = (&live.adl, live.adl_map.first()) {
            let s = lib.pmlog(*i).unwrap();
            for (n, [ok, v]) in s.iter().enumerate() {
                if *ok != 0 {
                    println!("pmlog {n}: {v}");
                }
            }
        }
    }
}
