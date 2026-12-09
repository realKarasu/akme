//! The Checkup page, the part every system shares: what the inventory holds and the rules that
//! read it. Gathering the facts is Windows work, in `win::checkup`.

pub mod bench;
pub mod parse;
pub mod perf;
pub mod rules;

use serde::Serialize;

#[cfg(windows)]
pub use rules::diagnose;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsInfo {
    pub edition: String,
    /// Such as "24H2".
    pub version: String,
    pub build: String,
    /// None when Windows does not say.
    pub activated: Option<bool>,
    pub uptime_secs: u64,
    pub manufacturer: String,
    pub model: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuInfo {
    pub name: String,
    pub cores: u32,
    pub threads: u32,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RamModule {
    pub capacity: u64,
    /// Rated speed in MT/s.
    pub speed: u32,
    /// Speed it runs at in MT/s.
    pub configured: u32,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryInfo {
    pub total: u64,
    pub used: u64,
    pub modules: Vec<RamModule>,
    pub slots: Option<u32>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub name: String,
    pub driver_version: String,
    /// Seconds since 1970.
    pub driver_date: Option<i64>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskInfo {
    pub model: String,
    /// "NVMe", "SSD", "HDD" or "Unknown".
    pub kind: String,
    pub size: u64,
    /// "Healthy", "Warning", "Unhealthy" or "Unknown".
    pub health: String,
    /// Share of the rated life used, when the disk reports it.
    pub wear: Option<u32>,
    pub read_errors: Option<u64>,
    pub power_on_hours: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeInfo {
    /// Such as "C:".
    pub letter: String,
    pub label: String,
    pub size: u64,
    pub free: u64,
    pub system: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetAdapter {
    pub name: String,
    /// Bits per second.
    pub speed: Option<u64>,
    pub ips: Vec<String>,
    pub dns: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Antivirus {
    pub name: String,
    pub enabled: bool,
    pub up_to_date: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirewallProfile {
    /// "Domain", "Private" or "Public".
    pub name: String,
    pub on: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BugCheck {
    /// Seconds since 1970.
    pub time: i64,
    /// Such as "0x0000009f".
    pub code: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppCrash {
    pub app: String,
    pub count: u32,
    pub last: i64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceError {
    pub name: String,
    pub code: u32,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerPlan {
    pub name: String,
    /// "saver", "balanced", "high", "ultimate" or "other".
    pub kind: String,
}

/// Everything the checkup read. A part Windows would not give stays empty.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub windows: WindowsInfo,
    pub cpu: CpuInfo,
    pub memory: MemoryInfo,
    pub gpus: Vec<GpuInfo>,
    pub disks: Vec<DiskInfo>,
    pub volumes: Vec<VolumeInfo>,
    pub network: Vec<NetAdapter>,
    pub monitors: Vec<String>,
    pub audio: Vec<String>,
    /// None when Security Center could not be read.
    pub antivirus: Option<Vec<Antivirus>>,
    /// Firewalls other than the one in Windows.
    pub other_firewalls: Vec<String>,
    pub firewall: Vec<FirewallProfile>,
    /// Seconds since 1970.
    pub last_update: Option<i64>,
    /// Why Windows waits for a restart. Empty when it does not.
    pub pending_reboot: Vec<String>,
    pub power_plan: Option<PowerPlan>,
    pub page_file: Option<bool>,
    pub programs: u32,
    /// Enabled programs that start with Windows.
    pub startup: u32,
    pub bugchecks: Vec<BugCheck>,
    /// Crash dumps from the last 30 days.
    pub minidumps: u32,
    pub app_crashes: Vec<AppCrash>,
    pub device_errors: Vec<DeviceError>,
    /// Parts that could not be read, in plain words.
    pub gaps: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Problem,
    Warning,
    Fine,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: String,
    pub severity: Severity,
    pub title: String,
    /// What it means.
    pub detail: String,
    /// What to do. Empty when nothing is needed.
    pub action: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckupReport {
    pub inventory: Inventory,
    pub findings: Vec<Finding>,
    /// Seconds since 1970.
    pub at: i64,
    pub admin: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckupProgress {
    pub step: u32,
    pub total: u32,
    pub label: String,
}
