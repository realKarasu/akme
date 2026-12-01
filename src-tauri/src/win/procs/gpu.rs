//! Graphics card load per program, from the "GPU Engine" counters Task Manager reads.

use std::collections::HashMap;
use windows::core::w;
use windows::core::PCWSTR;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};

const PDH_MORE_DATA: u32 = 0x8000_07D2;

pub struct GpuQuery {
    query: PDH_HQUERY,
    engines: PDH_HCOUNTER,
}

// The handles are only used under the state lock.
unsafe impl Send for GpuQuery {}

impl GpuQuery {
    pub fn open() -> Option<GpuQuery> {
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }
            let mut engines = PDH_HCOUNTER::default();
            if PdhAddEnglishCounterW(query, w!("\\GPU Engine(*)\\Utilization Percentage"), 0, &mut engines) != 0 {
                let _ = PdhCloseQuery(query);
                return None;
            }
            let _ = PdhCollectQueryData(query);
            Some(GpuQuery { query, engines })
        }
    }

    /// Load per process id since the last reading.
    pub fn read(&self) -> Option<HashMap<u32, f64>> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let (mut bytes, mut count) = (0u32, 0u32);
            if PdhGetFormattedCounterArrayW(self.engines, PDH_FMT_DOUBLE, &mut bytes, &mut count, None) != PDH_MORE_DATA || bytes == 0 {
                return Some(HashMap::new());
            }
            let mut buf = vec![0u64; (bytes as usize).div_ceil(8)];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(self.engines, PDH_FMT_DOUBLE, &mut bytes, &mut count, Some(items)) != 0 {
                return None;
            }
            let values: Vec<(String, f64)> = std::slice::from_raw_parts(items, count as usize)
                .iter()
                .filter(|i| i.FmtValue.CStatus == 0 && !i.szName.is_null())
                .map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue))
                .collect();
            Some(per_pid(&values))
        }
    }
}

impl Drop for GpuQuery {
    fn drop(&mut self) {
        unsafe {
            let _ = PdhCloseQuery(self.query);
        }
    }
}

/// Instances look like "pid_1234_luid_0x0_0x0_phys_0_eng_0_engtype_3D". As Task Manager does,
/// the engines of one kind are added up and the busiest kind is the program's load.
pub fn per_pid(values: &[(String, f64)]) -> HashMap<u32, f64> {
    let mut kinds: HashMap<(u32, &str), f64> = HashMap::new();
    for (name, v) in values {
        let Some(pid) = name.strip_prefix("pid_").and_then(|r| r.split('_').next()).and_then(|p| p.parse::<u32>().ok()) else {
            continue;
        };
        let kind = name.rsplit_once("engtype_").map(|(_, k)| k).unwrap_or("");
        *kinds.entry((pid, kind)).or_default() += v.max(0.0);
    }
    let mut out: HashMap<u32, f64> = HashMap::new();
    for ((pid, _), v) in kinds {
        let e = out.entry(pid).or_default();
        *e = e.max(v.min(100.0));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busiest_kind_per_pid() {
        let v = vec![
            ("pid_10_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 20.0),
            ("pid_10_luid_0x0_0x1_phys_0_eng_1_engtype_3D".to_string(), 15.0),
            ("pid_10_luid_0x0_0x1_phys_0_eng_5_engtype_VideoDecode".to_string(), 30.0),
            ("pid_11_luid_0x0_0x1_phys_0_eng_0_engtype_Copy".to_string(), 2.5),
            ("garbage".to_string(), 99.0),
        ];
        let m = per_pid(&v);
        assert_eq!(m.get(&10), Some(&35.0));
        assert_eq!(m.get(&11), Some(&2.5));
        assert_eq!(m.len(), 2);
    }
}
