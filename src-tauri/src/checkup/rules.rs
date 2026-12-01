//! The checkup's rules. Each reads the inventory and says what it found, good news included, so
//! the page shows what was checked.

use super::parse::device_code;
use super::{Finding, Inventory, Severity};

const DAY: i64 = 86_400;
const GB: u64 = 1_000_000_000;

fn finding(id: &str, severity: Severity, title: impl Into<String>, detail: impl Into<String>, action: impl Into<String>) -> Finding {
    Finding { id: id.into(), severity, title: title.into(), detail: detail.into(), action: action.into() }
}

fn fine(id: &str, title: impl Into<String>, detail: impl Into<String>) -> Finding {
    finding(id, Severity::Fine, title, detail, "")
}

fn gb(bytes: u64) -> String {
    format!("{:.0} GB", bytes as f64 / GB as f64)
}

/// Every rule, worst first. `now` is seconds since 1970.
pub fn diagnose(inv: &Inventory, now: i64) -> Vec<Finding> {
    let mut out = Vec::new();
    out.extend(disk_space(inv));
    out.extend(disk_health(inv));
    out.extend(gpu_driver(inv, now));
    out.extend(ram_speed(inv));
    out.extend(antivirus(inv));
    out.extend(firewall(inv));
    out.extend(pending_reboot(inv));
    out.extend(windows_update(inv, now));
    out.extend(uptime(inv));
    out.extend(startup(inv));
    out.extend(bluescreens(inv));
    out.extend(app_crashes(inv));
    out.extend(devices(inv));
    out.extend(power_plan(inv));
    out.extend(page_file(inv));
    out.extend(activation(inv));
    out.sort_by_key(|f| f.severity);
    out
}

pub fn disk_space(inv: &Inventory) -> Vec<Finding> {
    let mut out = Vec::new();
    for v in inv.volumes.iter().filter(|v| v.size > 0) {
        let ratio = v.free as f64 / v.size as f64;
        let what = if v.system { format!("{} (Windows)", v.letter) } else { v.letter.clone() };
        let detail = format!("{} free of {}.", gb(v.free), gb(v.size));
        if ratio < 0.05 || v.free < 5 * GB {
            out.push(finding(
                "disk-space",
                Severity::Problem,
                format!("{what} is almost full"),
                format!("{detail} Windows and games slow down or fail to update when a drive is this full."),
                "Free space with the Clean page, or move or uninstall large games.",
            ));
        } else if ratio < 0.10 || v.free < 15 * GB {
            out.push(finding(
                "disk-space",
                Severity::Warning,
                format!("{what} is getting full"),
                format!("{detail} Updates and game patches need room to unpack."),
                "Free some space before the next large update.",
            ));
        }
    }
    if out.is_empty() && !inv.volumes.is_empty() {
        out.push(fine("disk-space", "Drives have free space", "Every drive has at least 10 percent free."));
    }
    out
}

pub fn disk_health(inv: &Inventory) -> Vec<Finding> {
    let mut out = Vec::new();
    for d in &inv.disks {
        if d.health == "Unhealthy" {
            out.push(finding(
                "disk-health",
                Severity::Problem,
                format!("{} reports a failure", d.model),
                "The disk itself says it is failing. Data on it can be lost at any time.",
                "Back up what matters on it now, then replace the disk.",
            ));
        } else if d.health == "Warning" || d.wear.is_some_and(|w| w >= 90) {
            out.push(finding(
                "disk-health",
                Severity::Warning,
                format!("{} reports wear", d.model),
                match d.wear {
                    Some(w) => format!("The disk says {w} percent of its rated life is used."),
                    None => "The disk reports a warning about its health.".into(),
                },
                "Keep a backup of what matters on it and plan to replace it.",
            ));
        } else if d.read_errors.is_some_and(|e| e > 0) {
            out.push(finding(
                "disk-health",
                Severity::Warning,
                format!("{} had read errors", d.model),
                format!("{} reads failed and could not be corrected.", d.read_errors.unwrap_or(0)),
                "Keep a backup. If the count grows, replace the disk.",
            ));
        }
    }
    if out.is_empty() && !inv.disks.is_empty() {
        let known = inv.disks.iter().any(|d| d.health == "Healthy");
        out.push(fine(
            "disk-health",
            if known { "Disks report good health" } else { "Disk health not reported" },
            if known { "No disk reports a warning." } else { "The disks did not report their health to Windows." },
        ));
    }
    out
}

pub fn gpu_driver(inv: &Inventory, now: i64) -> Vec<Finding> {
    let mut out = Vec::new();
    for g in &inv.gpus {
        let name = g.name.to_lowercase();
        if name.contains("basic display") || name.contains("basic render") {
            out.push(finding(
                "gpu-driver",
                Severity::Problem,
                "No graphics driver",
                "Windows uses its basic display driver. Games run slowly or not at all.",
                "Install the driver from the maker of your graphics card (AMD, NVIDIA or Intel).",
            ));
            continue;
        }
        if name.contains("virtual") || name.contains("remote") || name.contains("parsec") || name.contains("meta") {
            continue;
        }
        if let Some(date) = g.driver_date {
            let days = (now - date) / DAY;
            if days > 183 {
                out.push(finding(
                    "gpu-driver",
                    Severity::Warning,
                    format!("Old driver for {}", g.name),
                    format!("The graphics driver is about {} months old. New games often need a recent one.", days / 30),
                    "Update it from the maker's app or site.",
                ));
            }
        }
    }
    if out.is_empty() && !inv.gpus.is_empty() {
        out.push(fine("gpu-driver", "Graphics driver is recent", "The driver is less than six months old."));
    }
    out
}

pub fn ram_speed(inv: &Inventory) -> Vec<Finding> {
    let slow: Vec<_> = inv.memory.modules.iter().filter(|m| m.speed > 0 && m.configured > 0 && m.configured * 10 < m.speed * 9).collect();
    if let Some(m) = slow.first() {
        return vec![finding(
            "ram-speed",
            Severity::Warning,
            "Memory runs below its rated speed",
            format!("Rated for {} MT/s, it runs at {} MT/s. The memory profile (XMP or EXPO) is probably off.", m.speed, m.configured),
            "Turn on XMP or EXPO in the BIOS, if your board and memory support it.",
        )];
    }
    if inv.memory.modules.iter().any(|m| m.speed > 0 && m.configured > 0) {
        return vec![fine("ram-speed", "Memory runs at its rated speed", "The configured speed matches the rated one.")];
    }
    vec![]
}

pub fn antivirus(inv: &Inventory) -> Vec<Finding> {
    let Some(list) = &inv.antivirus else { return vec![] };
    let on: Vec<_> = list.iter().filter(|a| a.enabled).collect();
    if on.is_empty() {
        let defender_off = list.iter().any(|a| a.name.to_lowercase().contains("defender"));
        return vec![finding(
            "antivirus",
            Severity::Problem,
            if defender_off { "Microsoft Defender is off" } else { "No antivirus is on" },
            "Nothing scans files as they arrive.",
            "Turn real-time protection back on in Windows Security, or turn on your antivirus.",
        )];
    }
    if let Some(old) = on.iter().find(|a| !a.up_to_date) {
        return vec![finding(
            "antivirus",
            Severity::Warning,
            format!("{} is out of date", old.name),
            "Its virus definitions are old, so it misses recent threats.",
            "Open it and update it.",
        )];
    }
    let names: Vec<_> = on.iter().map(|a| a.name.as_str()).collect();
    vec![fine("antivirus", "Antivirus is on", format!("{} is on and up to date.", names.join(", ")))]
}

pub fn firewall(inv: &Inventory) -> Vec<Finding> {
    if inv.firewall.is_empty() {
        return vec![];
    }
    let off: Vec<_> = inv.firewall.iter().filter(|p| !p.on).map(|p| p.name.as_str()).collect();
    if off.is_empty() {
        return vec![fine("firewall", "Firewall is on", "Windows Firewall is on for every network type.")];
    }
    if !inv.other_firewalls.is_empty() {
        return vec![fine(
            "firewall",
            "Another firewall is in charge",
            format!("{} handles the firewall.", inv.other_firewalls.join(", ")),
        )];
    }
    let all = off.len() == inv.firewall.len();
    vec![finding(
        "firewall",
        if all { Severity::Problem } else { Severity::Warning },
        "Firewall is off",
        format!("Windows Firewall is off for: {}. Anything on the network can reach open ports.", off.join(", ")),
        "Turn it on in Windows Security, Firewall and network protection.",
    )]
}

pub fn pending_reboot(inv: &Inventory) -> Vec<Finding> {
    if inv.pending_reboot.is_empty() {
        return vec![fine("reboot", "No restart pending", "Windows is not waiting for a restart.")];
    }
    vec![finding(
        "reboot",
        Severity::Warning,
        "Windows waits for a restart",
        format!("{} Some updates and drivers only finish after it.", inv.pending_reboot.join(" ")),
        "Restart the PC when you can.",
    )]
}

pub fn windows_update(inv: &Inventory, now: i64) -> Vec<Finding> {
    let Some(last) = inv.last_update else { return vec![] };
    let days = (now - last) / DAY;
    if days > 60 {
        return vec![finding(
            "windows-update",
            Severity::Warning,
            "Windows has not updated in a while",
            format!("The last update was installed {days} days ago. Windows normally updates every month."),
            "Open Settings, Windows Update, and check for updates.",
        )];
    }
    vec![fine("windows-update", "Windows is up to date", format!("The last update was installed {days} days ago."))]
}

pub fn uptime(inv: &Inventory) -> Vec<Finding> {
    let days = inv.windows.uptime_secs / DAY as u64;
    if days >= 14 {
        return vec![finding(
            "uptime",
            Severity::Warning,
            format!("Running for {days} days"),
            "Fast startup keeps Windows from fully restarting when you shut down. Leaks and stuck drivers build up.",
            "Use Restart, not Shut down, from time to time.",
        )];
    }
    vec![]
}

pub fn startup(inv: &Inventory) -> Vec<Finding> {
    if inv.startup > 15 {
        return vec![finding(
            "startup",
            Severity::Warning,
            format!("{} programs start with Windows", inv.startup),
            "Each one slows the start and uses memory in the background.",
            "See the list on the Processes page and turn off what you do not need in Task Manager, Startup apps.",
        )];
    }
    vec![fine("startup", "Few programs at startup", format!("{} programs start with Windows.", inv.startup))]
}

pub fn bluescreens(inv: &Inventory) -> Vec<Finding> {
    let n = inv.bugchecks.len().max(inv.minidumps as usize);
    if n == 0 {
        return vec![fine("bsod", "No blue screens", "No crash of Windows in the last 30 days.")];
    }
    let codes: Vec<_> = inv.bugchecks.iter().take(3).map(|b| b.code.as_str()).collect();
    let detail = if codes.is_empty() {
        format!("{n} crash dumps in the last 30 days.")
    } else {
        format!("{n} crashes of Windows in the last 30 days (codes {}).", codes.join(", "))
    };
    vec![finding(
        "bsod",
        if n >= 3 { Severity::Problem } else { Severity::Warning },
        "Recent blue screens",
        detail,
        "Undo recent overclocks, then update the graphics and chipset drivers. Search the code to find the cause.",
    )]
}

pub fn app_crashes(inv: &Inventory) -> Vec<Finding> {
    let top: Vec<_> = inv.app_crashes.iter().filter(|c| c.count >= 3).take(3).collect();
    if top.is_empty() {
        return vec![fine("app-crashes", "Apps run without crashing", "No app crashed three times or more in 30 days.")];
    }
    let list: Vec<_> = top.iter().map(|c| format!("{} ({} times)", c.app, c.count)).collect();
    vec![finding(
        "app-crashes",
        Severity::Warning,
        "Some apps keep crashing",
        format!("In the last 30 days: {}.", list.join(", ")),
        "Update or reinstall them. A game that crashes often can also point to an unstable overclock.",
    )]
}

pub fn devices(inv: &Inventory) -> Vec<Finding> {
    let bad: Vec<_> = inv.device_errors.iter().filter(|d| d.code != 22 && d.code != 45).collect();
    if bad.is_empty() {
        return vec![fine("devices", "Devices work", "Device Manager reports no errors.")];
    }
    let list: Vec<_> = bad.iter().take(4).map(|d| format!("{}: {}", d.name, device_code(d.code))).collect();
    vec![finding(
        "devices",
        Severity::Warning,
        format!("{} devices have errors", bad.len()),
        list.join(" "),
        "Open Device Manager, then update or reinstall their drivers.",
    )]
}

pub fn power_plan(inv: &Inventory) -> Vec<Finding> {
    let Some(p) = &inv.power_plan else { return vec![] };
    if p.kind == "saver" {
        return vec![finding(
            "power-plan",
            Severity::Warning,
            "Power saver plan is on",
            "The processor is held back to save energy. Games run slower.",
            "Pick Balanced or High performance in Control Panel, Power Options.",
        )];
    }
    vec![fine("power-plan", format!("Power plan: {}", p.name), "The processor can reach its full speed.")]
}

pub fn page_file(inv: &Inventory) -> Vec<Finding> {
    match inv.page_file {
        Some(false) => vec![finding(
            "page-file",
            Severity::Warning,
            "Page file is off",
            "Without it, apps and games crash when memory runs out, even with plenty of RAM.",
            "Let Windows manage it: System, Advanced system settings, Performance, Virtual memory.",
        )],
        Some(true) => vec![fine("page-file", "Page file is on", "Windows can move memory to disk when it runs out.")],
        None => vec![],
    }
}

pub fn activation(inv: &Inventory) -> Vec<Finding> {
    match inv.windows.activated {
        Some(false) => vec![finding(
            "activation",
            Severity::Warning,
            "Windows is not activated",
            "Some personal settings are locked and a reminder shows on the desktop.",
            "Activate it in Settings, System, Activation.",
        )],
        _ => vec![],
    }
}

#[cfg(test)]
// Each test builds one inventory and changes it step by step.
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::super::*;
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn sev(list: &[Finding], id: &str) -> Option<Severity> {
        list.iter().find(|f| f.id == id).map(|f| f.severity)
    }

    #[test]
    fn disk_space_levels() {
        let mut inv = Inventory::default();
        inv.volumes = vec![VolumeInfo { letter: "C:".into(), size: 500 * GB, free: 3 * GB, system: true, ..Default::default() }];
        assert_eq!(sev(&disk_space(&inv), "disk-space"), Some(Severity::Problem));
        inv.volumes[0].free = 40 * GB;
        assert_eq!(sev(&disk_space(&inv), "disk-space"), Some(Severity::Warning));
        inv.volumes[0].free = 200 * GB;
        assert_eq!(sev(&disk_space(&inv), "disk-space"), Some(Severity::Fine));
    }

    #[test]
    fn disk_health_levels() {
        let mut inv = Inventory::default();
        inv.disks = vec![DiskInfo { model: "X".into(), health: "Healthy".into(), ..Default::default() }];
        assert_eq!(sev(&disk_health(&inv), "disk-health"), Some(Severity::Fine));
        inv.disks[0].wear = Some(95);
        assert_eq!(sev(&disk_health(&inv), "disk-health"), Some(Severity::Warning));
        inv.disks[0].health = "Unhealthy".into();
        assert_eq!(sev(&disk_health(&inv), "disk-health"), Some(Severity::Problem));
    }

    #[test]
    fn gpu_driver_age() {
        let mut inv = Inventory::default();
        inv.gpus = vec![GpuInfo { name: "AMD Radeon RX 7900 XTX".into(), driver_date: Some(NOW - 300 * DAY), ..Default::default() }];
        assert_eq!(sev(&gpu_driver(&inv, NOW), "gpu-driver"), Some(Severity::Warning));
        inv.gpus[0].driver_date = Some(NOW - 30 * DAY);
        assert_eq!(sev(&gpu_driver(&inv, NOW), "gpu-driver"), Some(Severity::Fine));
        inv.gpus[0].name = "Microsoft Basic Display Adapter".into();
        assert_eq!(sev(&gpu_driver(&inv, NOW), "gpu-driver"), Some(Severity::Problem));
    }

    #[test]
    fn ram_below_rated() {
        let mut inv = Inventory::default();
        inv.memory.modules = vec![RamModule { capacity: 16 << 30, speed: 6000, configured: 4800 }];
        assert_eq!(sev(&ram_speed(&inv), "ram-speed"), Some(Severity::Warning));
        inv.memory.modules[0].configured = 6000;
        assert_eq!(sev(&ram_speed(&inv), "ram-speed"), Some(Severity::Fine));
        inv.memory.modules[0].configured = 0;
        assert!(ram_speed(&inv).is_empty());
    }

    #[test]
    fn antivirus_states() {
        let mut inv = Inventory::default();
        assert!(antivirus(&inv).is_empty());
        inv.antivirus = Some(vec![Antivirus { name: "Windows Defender".into(), enabled: false, up_to_date: true }]);
        let f = antivirus(&inv);
        assert_eq!(f[0].severity, Severity::Problem);
        assert!(f[0].title.contains("Defender"));
        inv.antivirus = Some(vec![]);
        assert_eq!(antivirus(&inv)[0].title, "No antivirus is on");
        inv.antivirus = Some(vec![Antivirus { name: "Windows Defender".into(), enabled: true, up_to_date: false }]);
        assert_eq!(sev(&antivirus(&inv), "antivirus"), Some(Severity::Warning));
        inv.antivirus = Some(vec![Antivirus { name: "Windows Defender".into(), enabled: true, up_to_date: true }]);
        assert_eq!(sev(&antivirus(&inv), "antivirus"), Some(Severity::Fine));
    }

    #[test]
    fn firewall_states() {
        let mut inv = Inventory::default();
        let p = |n: &str, on| FirewallProfile { name: n.into(), on };
        inv.firewall = vec![p("Domain", true), p("Private", true), p("Public", false)];
        assert_eq!(sev(&firewall(&inv), "firewall"), Some(Severity::Warning));
        inv.firewall = vec![p("Private", false), p("Public", false)];
        assert_eq!(sev(&firewall(&inv), "firewall"), Some(Severity::Problem));
        inv.other_firewalls = vec!["Other Firewall".into()];
        assert_eq!(sev(&firewall(&inv), "firewall"), Some(Severity::Fine));
    }

    #[test]
    fn time_rules() {
        let mut inv = Inventory::default();
        inv.last_update = Some(NOW - 90 * DAY);
        assert_eq!(sev(&windows_update(&inv, NOW), "windows-update"), Some(Severity::Warning));
        inv.last_update = Some(NOW - 10 * DAY);
        assert_eq!(sev(&windows_update(&inv, NOW), "windows-update"), Some(Severity::Fine));
        inv.windows.uptime_secs = 20 * DAY as u64;
        assert_eq!(sev(&uptime(&inv), "uptime"), Some(Severity::Warning));
        inv.windows.uptime_secs = DAY as u64;
        assert!(uptime(&inv).is_empty());
        inv.pending_reboot = vec!["Updates are waiting.".into()];
        assert_eq!(sev(&pending_reboot(&inv), "reboot"), Some(Severity::Warning));
    }

    #[test]
    fn crash_rules() {
        let mut inv = Inventory::default();
        assert_eq!(sev(&bluescreens(&inv), "bsod"), Some(Severity::Fine));
        inv.bugchecks = vec![BugCheck { time: NOW, code: "0x0000009f".into() }];
        assert_eq!(sev(&bluescreens(&inv), "bsod"), Some(Severity::Warning));
        inv.minidumps = 4;
        assert_eq!(sev(&bluescreens(&inv), "bsod"), Some(Severity::Problem));
        inv.app_crashes = vec![AppCrash { app: "game.exe".into(), count: 2, last: NOW }];
        assert_eq!(sev(&app_crashes(&inv), "app-crashes"), Some(Severity::Fine));
        inv.app_crashes[0].count = 5;
        let f = app_crashes(&inv);
        assert_eq!(f[0].severity, Severity::Warning);
        assert!(f[0].detail.contains("game.exe (5 times)"));
    }

    #[test]
    fn device_rules() {
        let mut inv = Inventory::default();
        inv.device_errors = vec![DeviceError { name: "Old thing".into(), code: 22 }];
        assert_eq!(sev(&devices(&inv), "devices"), Some(Severity::Fine));
        inv.device_errors.push(DeviceError { name: "USB".into(), code: 43 });
        assert_eq!(sev(&devices(&inv), "devices"), Some(Severity::Warning));
    }

    #[test]
    fn small_rules() {
        let mut inv = Inventory::default();
        inv.startup = 20;
        assert_eq!(sev(&startup(&inv), "startup"), Some(Severity::Warning));
        inv.power_plan = Some(PowerPlan { name: "Power saver".into(), kind: "saver".into() });
        assert_eq!(sev(&power_plan(&inv), "power-plan"), Some(Severity::Warning));
        inv.page_file = Some(false);
        assert_eq!(sev(&page_file(&inv), "page-file"), Some(Severity::Warning));
        inv.windows.activated = Some(false);
        assert_eq!(sev(&activation(&inv), "activation"), Some(Severity::Warning));
    }

    #[test]
    fn worst_first_and_no_em_dash() {
        let mut inv = Inventory::default();
        inv.page_file = Some(true);
        inv.antivirus = Some(vec![]);
        let all = diagnose(&inv, NOW);
        assert_eq!(all[0].severity, Severity::Problem);
        assert!(all.windows(2).all(|w| w[0].severity <= w[1].severity));
        for f in &all {
            for s in [&f.title, &f.detail, &f.action] {
                assert!(!s.contains('\u{2014}') && !s.contains('!'), "{s}");
            }
        }
    }
}
