//! The Processes page, the part every system shares: what a row holds, and the rules that turn
//! facts about a program (signature, folder, service, autostart) into a trust level.

pub mod cmdline;
pub mod trust;

use serde::Serialize;

#[cfg(windows)]
pub use trust::{judge, Facts, Place, Signature};

/// How far a program can be trusted, from facts only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TrustLevel {
    Trusted,
    Check,
    Suspicious,
    /// The signature is still being checked.
    Pending,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trust {
    pub level: TrustLevel,
    /// Who signed the file, as written in its certificate.
    pub signer: Option<String>,
    /// The facts behind the level, in plain words.
    pub reasons: Vec<String>,
}

impl Trust {
    pub fn pending() -> Self {
        Trust { level: TrustLevel::Pending, signer: None, reasons: vec!["Checking the signature.".into()] }
    }
}

/// One program in the list: every running copy of the same file, added up.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessGroup {
    /// The file path in lower case, or the name when the path cannot be read.
    pub key: String,
    pub name: String,
    pub path: Option<String>,
    pub pids: Vec<u32>,
    /// Share of the whole processor, 0 to 100.
    pub cpu: f64,
    /// Private working set, in bytes.
    pub memory: u64,
    /// Bytes per second.
    pub disk_read: f64,
    pub disk_write: f64,
    /// Busiest GPU engine, 0 to 100, when Windows gives the figure.
    pub gpu: Option<f64>,
    pub user: Option<String>,
    /// When the oldest copy started, in milliseconds since 1970.
    pub started: Option<i64>,
    /// Windows services that run inside it.
    pub services: Vec<String>,
    /// Also in the list of programs that start with Windows.
    pub autostart: bool,
    /// Ending it would stop Windows.
    pub critical: bool,
    pub trust: Trust,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessSnapshot {
    pub groups: Vec<ProcessGroup>,
    /// Whole processor, 0 to 100.
    pub cpu_total: f64,
    pub memory_used: u64,
    pub memory_total: u64,
    pub gpu_available: bool,
    /// Akmē runs as administrator, so it can read every process.
    pub admin: bool,
}

/// One program that starts with Windows. Read only.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupEntry {
    pub name: String,
    /// Where Windows keeps it, in plain words.
    pub source: String,
    pub command: String,
    pub path: Option<String>,
    /// Turned off in Task Manager or Settings.
    pub enabled: bool,
    pub trust: Trust,
}

/// Processes Windows cannot live without. Ending one stops the PC.
pub const CRITICAL: &[&str] = &["csrss.exe", "wininit.exe", "lsass.exe", "smss.exe", "services.exe", "winlogon.exe", "system"];

/// Entries of the process list that are not programs on disk.
pub const PSEUDO: &[&str] = &["system", "system idle process", "idle", "registry", "memory compression", "secure system", "vmmem"];

/// The name given to a process, with or without ".exe", compared in lower case.
pub fn is_critical(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    CRITICAL.iter().any(|c| *c == n || c.strip_suffix(".exe") == Some(n.as_str()))
}

pub fn is_pseudo(name: &str) -> bool {
    PSEUDO.contains(&name.trim().to_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn critical_names() {
        assert!(is_critical("lsass.exe"));
        assert!(is_critical("LSASS"));
        assert!(is_critical("System"));
        assert!(!is_critical("chrome.exe"));
        assert!(!is_critical("svchost.exe"));
    }

    #[test]
    fn pseudo_names() {
        assert!(is_pseudo("Registry"));
        assert!(is_pseudo("Memory Compression"));
        assert!(!is_pseudo("explorer.exe"));
    }
}
