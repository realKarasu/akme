//! The Checkup page: reads this PC through WMI over COM, in this process, and hands the facts
//! to the rules in `crate::checkup`. One connection per namespace serves every query, so a
//! checkup takes seconds and starts no PowerShell. Nothing is changed.

mod events;
mod gpubench;
pub mod perf;
mod security;
mod system;
mod wmi;

use crate::checkup::{diagnose, CheckupProgress, CheckupReport, Inventory};
use crate::win::procs::{self, Com};
use wmi::Wmi;

const STEPS: [&str; 8] =
    ["Windows and the PC", "Graphics", "Disks", "Network and sound", "Protection", "Updates and settings", "Crashes", "Devices"];

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Runs every step in order. Blocking: call it off the UI thread.
pub fn run(progress: impl Fn(CheckupProgress)) -> Result<CheckupReport, String> {
    let _com = Com::init();
    let mut inv = Inventory::default();
    let step = |i: usize| progress(CheckupProgress { step: i as u32 + 1, total: STEPS.len() as u32, label: STEPS[i].into() });

    step(0);
    let Some(cim) = Wmi::connect(r"ROOT\CIMV2") else {
        inv.gaps.push("Windows Management Instrumentation did not answer, so most of this PC could not be read.".into());
        let findings = diagnose(&inv, now());
        return Ok(CheckupReport { inventory: inv, findings, at: now(), admin: procs::admin() });
    };
    inv.windows = system::windows(&cim, &mut inv.gaps);
    inv.cpu = system::cpu(&cim);
    inv.memory = system::memory(&cim);

    step(1);
    inv.gpus = system::gpus(&cim);
    inv.monitors = system::monitors(Wmi::connect(r"ROOT\WMI").as_ref());

    step(2);
    let storage = Wmi::connect(r"ROOT\Microsoft\Windows\Storage");
    inv.disks = system::disks(storage.as_ref(), &cim);
    inv.volumes = system::volumes(&cim);
    if inv.disks.iter().all(|d| d.wear.is_none() && d.power_on_hours.is_none()) && !procs::admin() {
        inv.gaps.push("Disk wear and errors: Windows only shares them with an administrator.".into());
    }

    step(3);
    inv.network = system::network(&cim);
    inv.audio = system::audio(&cim);

    step(4);
    let center = Wmi::connect(r"ROOT\SecurityCenter2");
    inv.antivirus = security::antivirus(center.as_ref());
    if inv.antivirus.is_none() {
        inv.gaps.push("The antivirus state from Windows Security.".into());
    }
    inv.other_firewalls = security::other_firewalls(center.as_ref());
    inv.firewall = security::firewall();

    step(5);
    inv.last_update = security::last_update(&cim);
    inv.pending_reboot = security::pending_reboot();
    inv.power_plan = security::power_plan();
    inv.page_file = security::page_file();
    inv.programs = security::programs();
    inv.startup = procs::startup::raw().iter().filter(|r| r.enabled).count() as u32;

    step(6);
    inv.bugchecks = events::bugchecks(&mut inv.gaps);
    inv.minidumps = events::minidumps();
    inv.app_crashes = events::app_crashes(&mut inv.gaps);

    step(7);
    inv.device_errors = events::device_errors(&cim);

    let at = now();
    let findings = diagnose(&inv, at);
    Ok(CheckupReport { inventory: inv, findings, at, admin: procs::admin() })
}

#[cfg(test)]
mod tests {
    /// Reads this PC, changes nothing: `cargo test -- --ignored reads_this_pc_checkup --nocapture`.
    #[test]
    #[ignore]
    fn reads_this_pc_checkup() {
        let t = std::time::Instant::now();
        let r = super::run(|p| eprintln!("{}/{} {}", p.step, p.total, p.label)).unwrap();
        eprintln!("{:#?}", r.inventory);
        for f in &r.findings {
            eprintln!("{:?} {}: {}", f.severity, f.title, f.detail);
        }
        eprintln!("took {:?}", t.elapsed());
        assert!(!r.inventory.windows.edition.is_empty());
    }
}
