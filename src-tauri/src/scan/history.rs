//! The last 20 files scanned, kept in Akmē's data folder (hash, name, verdict, date).

use super::defender::DefenderResult;
use super::vt::VtStats;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

pub const KEEP: usize = 20;
const FILE: &str = "scan-history.json";
static LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct HistoryEntry {
    pub sha256: String,
    pub name: String,
    /// Unix seconds of the last scan.
    pub date: u64,
    /// "clean", "threat", "malicious", "suspicious" or "unknown".
    pub verdict: String,
    /// Defender's state for this file, if it ran.
    pub defender: Option<String>,
    /// VirusTotal's counts, if it was asked.
    pub vt: Option<VtStats>,
}

/// One word for what Defender and VirusTotal said together. Defender's local find wins; on
/// VirusTotal, three engines or more is malicious, one or two (or a suspicious one) is suspicious.
pub fn verdict(defender: Option<&str>, vt: Option<&VtStats>) -> &'static str {
    if defender == Some("threat") {
        return "threat";
    }
    if let Some(s) = vt {
        if s.malicious >= 3 {
            return "malicious";
        }
        if s.malicious > 0 || s.suspicious > 0 {
            return "suspicious";
        }
        if s.total() > 0 {
            return "clean";
        }
    }
    if defender == Some("clean") {
        "clean"
    } else {
        "unknown"
    }
}

/// What a scan learned, merged into the list: the entry for that hash moves to the top.
pub fn merge(list: &mut Vec<HistoryEntry>, sha256: &str, name: &str, now: u64, defender: Option<&DefenderResult>, vt: Option<&VtStats>) {
    let mut entry = match list.iter().position(|e| e.sha256 == sha256) {
        Some(i) => list.remove(i),
        None => HistoryEntry { sha256: sha256.into(), ..Default::default() },
    };
    if !name.is_empty() {
        entry.name = name.into();
    }
    entry.date = now;
    if let Some(d) = defender {
        entry.defender = Some(d.state.clone());
    }
    if let Some(v) = vt {
        entry.vt = Some(v.clone());
    }
    entry.verdict = verdict(entry.defender.as_deref(), entry.vt.as_ref()).into();
    list.insert(0, entry);
    list.truncate(KEEP);
}

fn path() -> PathBuf {
    crate::settings::data_dir().join(FILE)
}

pub fn load() -> Vec<HistoryEntry> {
    let _guard = LOCK.lock();
    std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Adds what a scan learned to the saved list. A failure to save only loses history.
pub fn record(sha256: &str, name: &str, defender: Option<&DefenderResult>, vt: Option<&VtStats>) -> Vec<HistoryEntry> {
    let _guard = LOCK.lock();
    let file = path();
    let mut list: Vec<HistoryEntry> = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    merge(&mut list, sha256, name, now, defender, vt);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(&list) {
        let _ = std::fs::write(&file, text);
    }
    list
}

pub fn clear() {
    let _guard = LOCK.lock();
    let _ = std::fs::remove_file(path());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(malicious: u32, suspicious: u32, undetected: u32) -> VtStats {
        VtStats { malicious, suspicious, undetected, ..Default::default() }
    }

    #[test]
    fn verdicts() {
        assert_eq!(verdict(Some("threat"), Some(&stats(0, 0, 70))), "threat");
        assert_eq!(verdict(Some("clean"), Some(&stats(5, 0, 60))), "malicious");
        assert_eq!(verdict(None, Some(&stats(1, 0, 60))), "suspicious");
        assert_eq!(verdict(None, Some(&stats(0, 1, 60))), "suspicious");
        assert_eq!(verdict(Some("notActive"), Some(&stats(0, 0, 60))), "clean");
        assert_eq!(verdict(Some("clean"), None), "clean");
        assert_eq!(verdict(Some("failed"), None), "unknown");
        assert_eq!(verdict(None, Some(&VtStats::default())), "unknown");
    }

    #[test]
    fn merges_and_keeps_twenty() {
        let mut list = Vec::new();
        for i in 0..25 {
            merge(&mut list, &format!("{i:064}"), &format!("f{i}.exe"), i, Some(&DefenderResult::new("clean", None)), None);
        }
        assert_eq!(list.len(), KEEP);
        assert_eq!(list[0].name, "f24.exe");
        // A VirusTotal answer for an older file moves it to the top and keeps Defender's word.
        merge(&mut list, &format!("{:064}", 10), "", 99, None, Some(&stats(4, 0, 50)));
        assert_eq!(list.len(), KEEP);
        assert_eq!(list[0].name, "f10.exe");
        assert_eq!(list[0].defender.as_deref(), Some("clean"));
        assert_eq!(list[0].verdict, "malicious");
        assert_eq!(list[0].date, 99);
    }
}
