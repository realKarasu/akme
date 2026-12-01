//! Protection, updates and settings: Security Center, the firewall, the last update, a waiting
//! restart, the power plan, the page file and what is installed.

use super::wmi::{Get, Wmi};
use crate::checkup::parse::{av_state, indirect_name, page_file_on, power_kind, update_date};
use crate::checkup::{Antivirus, FirewallProfile, PowerPlan};
use std::collections::HashSet;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

/// None when Security Center could not be read (it does not exist on Windows Server).
pub fn antivirus(center: Option<&Wmi>) -> Option<Vec<Antivirus>> {
    let rows = center?.query("SELECT displayName, productState FROM AntiVirusProduct", &["displayName", "productState"])?;
    Some(
        rows.iter()
            .map(|r| {
                let (enabled, up_to_date) = av_state(r.num("productState").unwrap_or(0) as u32);
                Antivirus { name: r.text("displayName"), enabled, up_to_date }
            })
            .collect(),
    )
}

pub fn other_firewalls(center: Option<&Wmi>) -> Vec<String> {
    let Some(c) = center else { return Vec::new() };
    c.query("SELECT displayName FROM FirewallProduct", &["displayName"]).unwrap_or_default().iter().map(|r| r.text("displayName")).collect()
}

/// A group policy wins over the setting in Windows Security.
pub fn firewall() -> Vec<FirewallProfile> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let read = |key: String| hklm.open_subkey(key).and_then(|k| k.get_value::<u32, _>("EnableFirewall")).ok();
    [
        ("Domain", "DomainProfile", "DomainProfile"),
        ("Private", "PrivateProfile", "StandardProfile"),
        ("Public", "PublicProfile", "PublicProfile"),
    ]
    .into_iter()
    .filter_map(|(name, policy, local)| {
        let on = read(format!(r"SOFTWARE\Policies\Microsoft\WindowsFirewall\{policy}"))
            .or_else(|| read(format!(r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\{local}")))?;
        Some(FirewallProfile { name: name.into(), on: on != 0 })
    })
    .collect()
}

/// The newest date among the installed updates.
pub fn last_update(cim: &Wmi) -> Option<i64> {
    cim.query("SELECT InstalledOn FROM Win32_QuickFixEngineering", &["InstalledOn"])?
        .iter()
        .filter_map(|r| update_date(&r.text("InstalledOn")))
        .max()
}

pub fn pending_reboot() -> Vec<String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut out = Vec::new();
    if hklm.open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending").is_ok() {
        out.push("Windows components were updated.".into());
    }
    if hklm.open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired").is_ok() {
        out.push("Windows Update installed updates.".into());
    }
    out
}

pub fn power_plan() -> Option<PowerPlan> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let base = r"SYSTEM\CurrentControlSet\Control\Power\User";
    let active: String = hklm.open_subkey(format!(r"{base}\PowerSchemes")).ok()?.get_value("ActivePowerScheme").ok()?;
    let name = [format!(r"{base}\PowerSchemes\{active}"), format!(r"{base}\Default\PowerSchemes\{active}")]
        .iter()
        .find_map(|k| hklm.open_subkey(k).and_then(|k| k.get_value::<String, _>("FriendlyName")).ok())
        .map(|n| indirect_name(&n))
        .unwrap_or_default();
    let kind = power_kind(&active);
    let name = if name.is_empty() {
        match kind {
            "saver" => "Power saver",
            "balanced" => "Balanced",
            "high" => "High performance",
            "ultimate" => "Ultimate performance",
            _ => "Custom plan",
        }
        .to_string()
    } else {
        name
    };
    Some(PowerPlan { name, kind: kind.into() })
}

pub fn page_file() -> Option<bool> {
    let k = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management").ok()?;
    let lines: Vec<String> = k.get_value("PagingFiles").ok()?;
    Some(page_file_on(&lines))
}

/// Programs as Settings > Apps lists them: Windows parts and updates are not counted.
pub fn programs() -> u32 {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let mut seen = HashSet::new();
    for (root, key) in [
        (&hklm, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (&hklm, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (&hkcu, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    ] {
        let Ok(list) = root.open_subkey(key) else { continue };
        for sub in list.enum_keys().flatten() {
            let Ok(k) = list.open_subkey(&sub) else { continue };
            let Ok(name) = k.get_value::<String, _>("DisplayName") else { continue };
            if name.trim().is_empty()
                || k.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1
                || k.get_value::<String, _>("ParentKeyName").is_ok()
                || k.get_value::<String, _>("ReleaseType").is_ok_and(|t| t.contains("Update") || t == "Hotfix")
            {
                continue;
            }
            seen.insert(name.trim().to_lowercase());
        }
    }
    seen.len() as u32
}
