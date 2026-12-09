//! Crashes and broken devices: blue screens and program crashes from the event logs of the
//! last 30 days, crash dumps on disk, and devices Device Manager flags.

use super::wmi::{Get, Wmi};
use crate::checkup::parse::{iso_datetime, xml_attr, xml_data};
use crate::checkup::{AppCrash, BugCheck, DeviceError};
use std::collections::HashMap;
use std::time::{Duration, SystemTime};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::System::EventLog::{
    EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath, EvtQueryReverseDirection, EvtRender, EvtRenderEventXml, EVT_HANDLE,
};

const MONTH_MS: u64 = 30 * 24 * 3600 * 1000;

/// The XML of the newest matching events, at most `max`. None when the log could not be read.
fn events(channel: PCWSTR, xpath: &str, max: usize) -> Option<Vec<String>> {
    unsafe {
        let q = EvtQuery(None, channel, &HSTRING::from(xpath), EvtQueryChannelPath.0 | EvtQueryReverseDirection.0).ok()?;
        let mut out = Vec::new();
        let mut handles = [0isize; 32];
        while out.len() < max {
            let mut got = 0u32;
            if EvtNext(q, &mut handles, 2000, 0, &mut got).is_err() || got == 0 {
                break;
            }
            for &h in &handles[..got as usize] {
                if let Some(xml) = render(h) {
                    out.push(xml);
                }
                let _ = EvtClose(EVT_HANDLE(h));
            }
        }
        let _ = EvtClose(q);
        Some(out)
    }
}

unsafe fn render(h: isize) -> Option<String> {
    let (mut used, mut count) = (0u32, 0u32);
    let _ = EvtRender(None, EVT_HANDLE(h), EvtRenderEventXml.0, 0, None, &mut used, &mut count);
    if used == 0 {
        return None;
    }
    let mut buf = vec![0u16; (used as usize).div_ceil(2) + 1];
    EvtRender(None, EVT_HANDLE(h), EvtRenderEventXml.0, (buf.len() * 2) as u32, Some(buf.as_mut_ptr() as *mut _), &mut used, &mut count)
        .ok()?;
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

fn recent(provider: &str, id: u32) -> String {
    format!("*[System[Provider[@Name='{provider}'] and EventID={id} and TimeCreated[timediff(@SystemTime) <= {MONTH_MS}]]]")
}

/// Hardware errors Windows logged (WHEA) in the last `ms` milliseconds. None when the log
/// could not be read.
pub fn whea(ms: u64) -> Option<u32> {
    let xpath = format!("*[System[Provider[@Name='Microsoft-Windows-WHEA-Logger'] and TimeCreated[timediff(@SystemTime) <= {ms}]]]");
    events(w!("System"), &xpath, 1000).map(|v| v.len() as u32)
}

/// Blue screens, as Windows logs them after the restart that follows.
pub fn bugchecks(gaps: &mut Vec<String>) -> Vec<BugCheck> {
    let Some(list) = events(w!("System"), &recent("Microsoft-Windows-WER-SystemErrorReporting", 1001), 50) else {
        gaps.push("The System event log.".into());
        return Vec::new();
    };
    list.iter()
        .filter_map(|x| {
            let time = iso_datetime(&xml_attr(x, "TimeCreated", "SystemTime")?)?;
            let first = xml_data(x).into_iter().next().unwrap_or_default();
            let code = first.split_whitespace().next().unwrap_or("").to_lowercase();
            Some(BugCheck { time, code: if code.starts_with("0x") { code } else { "unknown".into() } })
        })
        .collect()
}

/// Crash dumps written in the last 30 days.
pub fn minidumps() -> u32 {
    let Ok(root) = std::env::var("SystemRoot") else { return 0 };
    let Ok(items) = std::fs::read_dir(std::path::Path::new(&root).join("Minidump")) else { return 0 };
    let since = SystemTime::now() - Duration::from_millis(MONTH_MS);
    items
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("dmp")))
        .filter(|e| e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= since))
        .count() as u32
}

/// Programs that crashed or stopped responding, the most frequent first.
pub fn app_crashes(gaps: &mut Vec<String>) -> Vec<AppCrash> {
    let mut by_app: HashMap<String, AppCrash> = HashMap::new();
    let mut read = false;
    for (provider, id) in [("Application Error", 1000), ("Application Hang", 1002)] {
        let Some(list) = events(w!("Application"), &recent(provider, id), 400) else { continue };
        read = true;
        for x in &list {
            let Some(app) = xml_data(x).into_iter().next().filter(|a| !a.trim().is_empty()) else { continue };
            let time = xml_attr(x, "TimeCreated", "SystemTime").and_then(|t| iso_datetime(&t)).unwrap_or(0);
            let e = by_app.entry(app.to_lowercase()).or_insert_with(|| AppCrash { app: app.trim().to_string(), count: 0, last: 0 });
            e.count += 1;
            e.last = e.last.max(time);
        }
    }
    if !read {
        gaps.push("The Application event log.".into());
    }
    let mut out: Vec<AppCrash> = by_app.into_values().collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then(b.last.cmp(&a.last)));
    out.truncate(10);
    out
}

pub fn device_errors(cim: &Wmi) -> Vec<DeviceError> {
    cim.query(
        "SELECT Name, ConfigManagerErrorCode FROM Win32_PnPEntity WHERE ConfigManagerErrorCode <> 0",
        &["Name", "ConfigManagerErrorCode"],
    )
    .unwrap_or_default()
    .iter()
    .map(|r| DeviceError {
        name: Some(r.text("Name")).filter(|n| !n.is_empty()).unwrap_or_else(|| "Unnamed device".into()),
        code: r.num("ConfigManagerErrorCode").unwrap_or(0) as u32,
    })
    .collect()
}
