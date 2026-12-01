//! Windows, the processor, memory, graphics, disks, network, screens and sound, from WMI.

use super::wmi::{Get, Row, Wmi};
use crate::checkup::parse::cim_datetime;
use crate::checkup::{CpuInfo, DiskInfo, GpuInfo, MemoryInfo, NetAdapter, RamModule, VolumeInfo, WindowsInfo};
use std::collections::HashMap;
use windows::Win32::System::SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

const WINDOWS_APP: &str = "55c92734-d682-4d71-983e-d6ec3f16059f";

fn first(rows: &Option<Vec<Row>>) -> Option<&Row> {
    rows.as_ref().and_then(|r| r.first())
}

pub fn windows(cim: &Wmi, gaps: &mut Vec<String>) -> WindowsInfo {
    let mut w = WindowsInfo::default();
    let os = cim.query("SELECT Caption, BuildNumber FROM Win32_OperatingSystem", &["Caption", "BuildNumber"]);
    match first(&os) {
        Some(r) => {
            w.edition = r.text("Caption").trim_start_matches("Microsoft ").to_string();
            w.build = r.text("BuildNumber");
        }
        None => gaps.push("The Windows edition.".into()),
    }
    if let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") {
        w.version = k.get_value::<String, _>("DisplayVersion").unwrap_or_default();
        if let Ok(ubr) = k.get_value::<u32, _>("UBR") {
            if !w.build.is_empty() {
                w.build = format!("{}.{ubr}", w.build);
            }
        }
    }
    w.uptime_secs = unsafe { GetTickCount64() } / 1000;
    // Only the Windows licence that holds a key says whether Windows is activated.
    let lic = cim.query(
        &format!(
            "SELECT LicenseStatus FROM SoftwareLicensingProduct WHERE ApplicationID = '{WINDOWS_APP}' AND PartialProductKey IS NOT NULL"
        ),
        &["LicenseStatus"],
    );
    w.activated = lic.as_ref().map(|rows| rows.iter().any(|r| r.num("LicenseStatus") == Some(1)));
    if w.activated.is_none() {
        gaps.push("The activation state.".into());
    }
    if let Some(r) = first(&cim.query("SELECT Manufacturer, Model FROM Win32_ComputerSystem", &["Manufacturer", "Model"])) {
        w.manufacturer = r.text("Manufacturer");
        w.model = r.text("Model");
    }
    w
}

pub fn cpu(cim: &Wmi) -> CpuInfo {
    let rows = cim.query(
        "SELECT Name, NumberOfCores, NumberOfLogicalProcessors FROM Win32_Processor",
        &["Name", "NumberOfCores", "NumberOfLogicalProcessors"],
    );
    let rows = rows.unwrap_or_default();
    CpuInfo {
        name: rows.first().map(|r| r.text("Name")).unwrap_or_default(),
        cores: rows.iter().filter_map(|r| r.num("NumberOfCores")).sum::<u64>() as u32,
        threads: rows.iter().filter_map(|r| r.num("NumberOfLogicalProcessors")).sum::<u64>() as u32,
    }
}

pub fn memory(cim: &Wmi) -> MemoryInfo {
    let mut m = MemoryInfo::default();
    let mut st = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut st) }.is_ok() {
        m.total = st.ullTotalPhys;
        m.used = st.ullTotalPhys.saturating_sub(st.ullAvailPhys);
    }
    let sticks =
        cim.query("SELECT Capacity, Speed, ConfiguredClockSpeed FROM Win32_PhysicalMemory", &["Capacity", "Speed", "ConfiguredClockSpeed"]);
    m.modules = sticks
        .unwrap_or_default()
        .iter()
        .map(|r| RamModule {
            capacity: r.num("Capacity").unwrap_or(0),
            speed: r.num("Speed").unwrap_or(0) as u32,
            configured: r.num("ConfiguredClockSpeed").unwrap_or(0) as u32,
        })
        .collect();
    let arrays = cim.query("SELECT MemoryDevices FROM Win32_PhysicalMemoryArray", &["MemoryDevices"]).unwrap_or_default();
    let slots: u64 = arrays.iter().filter_map(|r| r.num("MemoryDevices")).sum();
    m.slots = (slots > 0).then_some(slots as u32);
    m
}

pub fn gpus(cim: &Wmi) -> Vec<GpuInfo> {
    let rows = cim.query("SELECT Name, DriverVersion, DriverDate FROM Win32_VideoController", &["Name", "DriverVersion", "DriverDate"]);
    rows.unwrap_or_default()
        .iter()
        .filter(|r| {
            let n = r.text("Name").to_lowercase();
            !n.is_empty() && !n.contains("basic display") && !n.contains("remote display") && !n.contains("virtual")
        })
        .map(|r| GpuInfo {
            name: r.text("Name"),
            driver_version: r.text("DriverVersion"),
            driver_date: cim_datetime(&r.text("DriverDate")),
        })
        .collect()
}

pub fn disks(storage: Option<&Wmi>, cim: &Wmi) -> Vec<DiskInfo> {
    let Some(st) = storage else { return fallback_disks(cim) };
    let Some(rows) = st.query(
        "SELECT DeviceId, FriendlyName, MediaType, BusType, Size, HealthStatus FROM MSFT_PhysicalDisk",
        &["DeviceId", "FriendlyName", "MediaType", "BusType", "Size", "HealthStatus"],
    ) else {
        return fallback_disks(cim);
    };
    // The reliability counters need an administrator; without one the list is empty.
    let counters: HashMap<String, Row> = st
        .query(
            "SELECT DeviceId, Wear, ReadErrorsUncorrected, PowerOnHours FROM MSFT_StorageReliabilityCounter",
            &["DeviceId", "Wear", "ReadErrorsUncorrected", "PowerOnHours"],
        )
        .unwrap_or_default()
        .into_iter()
        .map(|r| (r.text("DeviceId"), r))
        .collect();
    rows.iter()
        .map(|r| {
            let kind = match (r.num("BusType"), r.num("MediaType")) {
                (Some(17), _) => "NVMe",
                (_, Some(4)) => "SSD",
                (_, Some(3)) => "HDD",
                _ => "Unknown",
            };
            let health = match r.num("HealthStatus") {
                Some(0) => "Healthy",
                Some(1) => "Warning",
                Some(2) => "Unhealthy",
                _ => "Unknown",
            };
            let c = counters.get(&r.text("DeviceId"));
            DiskInfo {
                model: r.text("FriendlyName"),
                kind: kind.into(),
                size: r.num("Size").unwrap_or(0),
                health: health.into(),
                // A wear of 0 is also what disks that do not track it report, so it is kept as is.
                wear: c.and_then(|c| c.num("Wear")).map(|w| w.min(100) as u32),
                read_errors: c.and_then(|c| c.num("ReadErrorsUncorrected")),
                power_on_hours: c.and_then(|c| c.num("PowerOnHours")),
            }
        })
        .collect()
}

fn fallback_disks(cim: &Wmi) -> Vec<DiskInfo> {
    cim.query("SELECT Model, Size, Status FROM Win32_DiskDrive", &["Model", "Size", "Status"])
        .unwrap_or_default()
        .iter()
        .map(|r| DiskInfo {
            model: r.text("Model"),
            kind: "Unknown".into(),
            size: r.num("Size").unwrap_or(0),
            health: if r.text("Status").eq_ignore_ascii_case("OK") { "Healthy" } else { "Unknown" }.into(),
            ..Default::default()
        })
        .collect()
}

pub fn volumes(cim: &Wmi) -> Vec<VolumeInfo> {
    let sys = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_uppercase();
    let mut out: Vec<VolumeInfo> = cim
        .query(
            "SELECT DeviceID, VolumeName, Size, FreeSpace FROM Win32_LogicalDisk WHERE DriveType = 3",
            &["DeviceID", "VolumeName", "Size", "FreeSpace"],
        )
        .unwrap_or_default()
        .iter()
        .filter(|r| r.num("Size").unwrap_or(0) > 0)
        .map(|r| {
            let letter = r.text("DeviceID").to_uppercase();
            VolumeInfo {
                system: letter == sys,
                letter,
                label: r.text("VolumeName"),
                size: r.num("Size").unwrap_or(0),
                free: r.num("FreeSpace").unwrap_or(0),
            }
        })
        .collect();
    out.sort_by(|a, b| a.letter.cmp(&b.letter));
    out
}

pub fn network(cim: &Wmi) -> Vec<NetAdapter> {
    let configs: HashMap<u64, Row> = cim
        .query(
            "SELECT Index, IPAddress, DNSServerSearchOrder FROM Win32_NetworkAdapterConfiguration WHERE IPEnabled = TRUE",
            &["Index", "IPAddress", "DNSServerSearchOrder"],
        )
        .unwrap_or_default()
        .into_iter()
        .filter_map(|r| Some((r.num("Index")?, r)))
        .collect();
    cim.query(
        "SELECT Index, NetConnectionID, Name, Speed FROM Win32_NetworkAdapter WHERE NetEnabled = TRUE AND PhysicalAdapter = TRUE",
        &["Index", "NetConnectionID", "Name", "Speed"],
    )
    .unwrap_or_default()
    .iter()
    .filter_map(|r| {
        let c = configs.get(&r.num("Index")?)?;
        let label = r.text("NetConnectionID");
        let name = if label.is_empty() { r.text("Name") } else { format!("{label} ({})", r.text("Name")) };
        Some(NetAdapter {
            name,
            // Some adapters report the largest number there is when they do not know.
            speed: r.num("Speed").filter(|s| *s > 0 && *s < u64::MAX / 2),
            ips: c.texts("IPAddress"),
            dns: c.texts("DNSServerSearchOrder"),
        })
    })
    .collect()
}

/// Screen names are stored as lists of character codes.
pub fn monitors(wmi: Option<&Wmi>) -> Vec<String> {
    let Some(w) = wmi else { return Vec::new() };
    w.query("SELECT UserFriendlyName, ManufacturerName FROM WmiMonitorID", &["UserFriendlyName", "ManufacturerName"])
        .unwrap_or_default()
        .iter()
        .map(|r| {
            let text = |k: &str| r.nums(k).into_iter().take_while(|&c| c != 0).filter_map(|c| char::from_u32(c as u32)).collect::<String>();
            let name = text("UserFriendlyName");
            if name.trim().is_empty() {
                format!("{} screen", text("ManufacturerName").trim())
            } else {
                name.trim().to_string()
            }
        })
        .filter(|n| !n.trim().is_empty() && n != " screen")
        .collect()
}

pub fn audio(cim: &Wmi) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    cim.query("SELECT Name FROM Win32_SoundDevice", &["Name"])
        .unwrap_or_default()
        .iter()
        .map(|r| r.text("Name"))
        .filter(|n| !n.is_empty() && seen.insert(n.to_lowercase()))
        .collect()
}
