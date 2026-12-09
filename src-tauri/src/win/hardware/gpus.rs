//! Graphics cards: DXGI for the list and video memory, the registry for the driver and the
//! PCI slot, the device tree for the PCIe link, and the graphics kernel for the slot each adapter
//! sits in. Nothing here needs administrator.

use super::GpuInfo;
use crate::vibrance::Vendor;
use windows::Wdk::Graphics::Direct3D::{
    D3DKMTCloseAdapter, D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo, D3DKMT_ADAPTERADDRESS, D3DKMT_CLOSEADAPTER,
    D3DKMT_OPENADAPTERFROMLUID, D3DKMT_QUERYADAPTERINFO, KMTQAITYPE_ADAPTERADDRESS,
};
use windows::core::GUID;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_Device_IDW, CM_Get_Parent, CM_Locate_DevNodeW, CM_LOCATE_DEVNODE_NORMAL,
};
use windows::Win32::Devices::Properties::DEVPROPTYPE;
use windows::Win32::Foundation::{DEVPROPKEY, LUID};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

const DISPLAY_CLASS: &str = "{4d36e968-e325-11ce-bfc1-08002be10318}";
const PCI_PROPS: GUID = GUID::from_u128(0x3ab22e31_8264_4b4e_9af5_a8d2d8e33e62);
const LINK_SPEED: DEVPROPKEY = DEVPROPKEY { fmtid: PCI_PROPS, pid: 9 };
const LINK_WIDTH: DEVPROPKEY = DEVPROPKEY { fmtid: PCI_PROPS, pid: 10 };
const MAX_LINK_SPEED: DEVPROPKEY = DEVPROPKEY { fmtid: PCI_PROPS, pid: 11 };
const MAX_LINK_WIDTH: DEVPROPKEY = DEVPROPKEY { fmtid: PCI_PROPS, pid: 12 };

/// Vendor, device, subsystem and revision from a PCI hardware id.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PciId {
    pub vendor: u32,
    pub device: u32,
    pub subsys: u32,
    pub rev: u32,
}

pub fn parse_pci_id(id: &str) -> Option<PciId> {
    let mut out = PciId::default();
    let mut seen = 0;
    for part in id.to_ascii_uppercase().split(['&', '\\']) {
        let field = |p: &str| u32::from_str_radix(&part[p.len()..], 16).ok();
        if part.starts_with("VEN_") {
            out.vendor = field("VEN_")?;
            seen |= 1;
        } else if part.starts_with("DEV_") {
            out.device = field("DEV_")?;
            seen |= 2;
        } else if part.starts_with("SUBSYS_") {
            out.subsys = field("SUBSYS_").unwrap_or(0);
        } else if part.starts_with("REV_") {
            out.rev = field("REV_").unwrap_or(0);
        }
    }
    (seen == 3).then_some(out)
}

/// Bus, device and function from LocationInformation, plain or as a resource string.
pub fn parse_location(s: &str) -> Option<(u32, u32, u32)> {
    let nums: Vec<u32> = if let (Some(a), Some(b)) = (s.rfind('('), s.rfind(')')) {
        s.get(a + 1..b)?.split(',').map(|n| n.trim().parse().ok()).collect::<Option<_>>()?
    } else {
        s.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()).map(|n| n.parse().ok()).collect::<Option<_>>()?
    };
    match nums.as_slice() {
        [b, d, f] => Some((*b, *d, *f)),
        _ => None,
    }
}

/// Registry dates are mm-dd-yyyy: shown as yyyy-mm-dd.
pub fn driver_date(s: &str) -> String {
    super::smbios::iso_date(s)
}

/// PCIe generation from the link speed code Windows stores.
pub fn pcie_gen(code: u32) -> Option<&'static str> {
    Some(match code {
        1 => "1.1",
        2 => "2.0",
        3 => "3.0",
        4 => "4.0",
        5 => "5.0",
        6 => "6.0",
        _ => return None,
    })
}

pub fn link_text(speed: u32, width: u32) -> Option<String> {
    let generation = pcie_gen(speed)?;
    (width > 0).then(|| format!("PCIe {generation} x{width}"))
}

/// The LUID as the graphics counters of Windows name it.
pub fn luid_key(high: i32, low: u32) -> String {
    format!("luid_0x{:08x}_0x{:08x}", high as u32, low)
}

/// One display device in the registry.
#[derive(Debug, Default)]
struct Device {
    instance: String,
    id: PciId,
    location: Option<(u32, u32, u32)>,
    driver: String,
}

fn display_devices() -> Vec<Device> {
    let mut out = Vec::new();
    let Ok(pci) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SYSTEM\CurrentControlSet\Enum\PCI") else { return out };
    for hw in pci.enum_keys().flatten() {
        let Some(id) = parse_pci_id(&hw) else { continue };
        let Ok(hw_key) = pci.open_subkey(&hw) else { continue };
        for inst in hw_key.enum_keys().flatten() {
            let Ok(k) = hw_key.open_subkey(&inst) else { continue };
            let driver: String = k.get_value("Driver").unwrap_or_default();
            let Some(sub) = driver.to_ascii_lowercase().strip_prefix(&format!("{DISPLAY_CLASS}\\")).map(String::from) else { continue };
            let location = k.get_value::<String, _>("LocationInformation").ok().and_then(|l| parse_location(&l));
            out.push(Device { instance: format!(r"PCI\{hw}\{inst}"), id, location, driver: sub });
        }
    }
    out
}

fn devnode(instance: &str) -> Option<u32> {
    let mut node = 0u32;
    let wide = windows::core::HSTRING::from(instance);
    (unsafe { CM_Locate_DevNodeW(&mut node, &wide, CM_LOCATE_DEVNODE_NORMAL) }.0 == 0).then_some(node)
}

fn u32_prop(node: u32, key: &DEVPROPKEY) -> Option<u32> {
    let mut kind = DEVPROPTYPE::default();
    let mut value = 0u32;
    let mut len = 4u32;
    let r = unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, Some((&mut value as *mut u32).cast()), &mut len, 0) };
    (r.0 == 0 && len == 4).then_some(value)
}

fn device_id(node: u32) -> Option<String> {
    let mut buf = [0u16; 256];
    (unsafe { CM_Get_Device_IDW(node, &mut buf, 0) }.0 == 0).then(|| {
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..n])
    })
}

/// (current link, best link). Cards with a switch inside (recent AMD) can report their own
/// internal link: the topmost bridge of the same maker is read first, then the card.
fn pcie_link(node: u32, vendor: u32) -> (Option<String>, Option<String>) {
    let mut top = node;
    let mut at = node;
    for _ in 0..4 {
        let mut parent = 0u32;
        if unsafe { CM_Get_Parent(&mut parent, at, 0) }.0 != 0 {
            break;
        }
        match device_id(parent).and_then(|id| parse_pci_id(&id)) {
            Some(p) if p.vendor == vendor => {
                top = parent;
                at = parent;
            }
            _ => break,
        }
    }
    // Windows often keeps the link on the card itself and not on its bridges.
    let read = |speed, width| {
        let at = |n| link_text(u32_prop(n, speed)?, u32_prop(n, width)?);
        at(top).or_else(|| at(node))
    };
    (read(&LINK_SPEED, &LINK_WIDTH), read(&MAX_LINK_SPEED, &MAX_LINK_WIDTH))
}

fn class_values(sub: &str) -> (Option<String>, Option<String>, Option<String>, Option<u64>) {
    let path = format!(r"SYSTEM\CurrentControlSet\Control\Class\{DISPLAY_CLASS}\{sub}");
    let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(path) else { return (None, None, None, None) };
    let text = |name: &str| k.get_value::<String, _>(name).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let memory = k.get_value::<u64, _>("HardwareInformation.qwMemorySize").ok().or_else(|| {
        let raw = k.get_raw_value("HardwareInformation.qwMemorySize").ok()?;
        let b: [u8; 8] = raw.bytes.get(..8)?.try_into().ok()?;
        Some(u64::from_le_bytes(b))
    });
    (text("DriverVersion"), text("DriverDate").map(|d| driver_date(&d)), text("ProviderName"), memory)
}

/// Whether an adapter is the graphics part of the processor (a Ryzen or Core iGPU), which sits on
/// the PCI bus like a card. DXCore's IsIntegrated says no for a Ryzen 7000 iGPU, so this reads the
/// adapter: NVIDIA makes no PC iGPU, Intel's reserve about 128 MB where an Arc card has 4 GB or
/// more, and AMD's are named "Graphics" without "RX".
/// shortcut: an AMD APU set to reserve 1 GB or more with an unusual name reads as a card.
pub fn processor_graphics(vendor: u32, name: &str, dedicated: u64) -> bool {
    let name = name.to_ascii_lowercase();
    match vendor {
        0x10DE => false,
        0x1002 => dedicated < 1 << 30 || (name.contains("graphics") && !name.contains(" rx ")),
        _ => dedicated < 1 << 30,
    }
}

/// The PCI bus, device and function of an adapter, from the graphics kernel.
fn pci_address(luid: LUID) -> Option<(u32, u32, u32)> {
    let mut open = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: luid, hAdapter: 0 };
    if unsafe { D3DKMTOpenAdapterFromLuid(&mut open) }.is_err() {
        return None;
    }
    let mut a = D3DKMT_ADAPTERADDRESS::default();
    let mut q = D3DKMT_QUERYADAPTERINFO {
        hAdapter: open.hAdapter,
        Type: KMTQAITYPE_ADAPTERADDRESS,
        pPrivateDriverData: (&mut a as *mut D3DKMT_ADAPTERADDRESS).cast(),
        PrivateDriverDataSize: std::mem::size_of::<D3DKMT_ADAPTERADDRESS>() as u32,
    };
    let ok = unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_ok();
    unsafe { _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: open.hAdapter }) };
    ok.then_some((a.BusNumber, a.DeviceNumber, a.FunctionNumber))
}

/// Every hardware graphics adapter: cards first, then processor graphics, each in DXGI order.
pub fn list() -> Vec<GpuInfo> {
    let mut out = Vec::new();
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return out };
    let mut seen: Vec<Option<(u32, u32, u32)>> = Vec::new();
    let mut devices = display_devices();
    for i in 0..16u32 {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(i) }) else { break };
        let Ok(d) = (unsafe { adapter.GetDesc1() }) else { continue };
        if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let luid = luid_key(d.AdapterLuid.HighPart, d.AdapterLuid.LowPart);
        if out.iter().any(|g: &GpuInfo| g.luid == luid) {
            continue;
        }
        // Windows can expose one card under two LUIDs (seen with an RTX 3060): one entry per PCI slot.
        let address = pci_address(d.AdapterLuid);
        if address.is_some() && seen.contains(&address) {
            continue;
        }
        let name = {
            let n = d.Description.iter().position(|&c| c == 0).unwrap_or(d.Description.len());
            String::from_utf16_lossy(&d.Description[..n]).trim().to_string()
        };
        // The present device with the same ids, in the same slot when the kernel gave it. Removed
        // cards keep a registry entry: skipped.
        let pos = devices.iter().position(|x| {
            x.id.vendor == d.VendorId
                && x.id.device == d.DeviceId
                && (x.id.subsys == d.SubSysId || d.SubSysId == 0)
                && (address.is_none() || x.location.is_none() || x.location == address)
                && devnode(&x.instance).is_some()
        });
        let dev = pos.map(|p| devices.remove(p));
        // No slot from the kernel and no device left for it: the card already listed, seen again.
        if address.is_none() && dev.is_none() && out.iter().any(|g| g.vendor_id == d.VendorId && g.device_id == d.DeviceId) {
            continue;
        }
        seen.push(address);
        let (driver_version, driver_date, driver_provider, reg_memory) =
            dev.as_ref().map_or((None, None, None, None), |x| class_values(&x.driver));
        let (link, max_link) = dev.as_ref().and_then(|x| devnode(&x.instance)).map_or((None, None), |n| pcie_link(n, d.VendorId));
        let dedicated = d.DedicatedVideoMemory as u64;
        let integrated = processor_graphics(d.VendorId, &name, dedicated);
        out.push(GpuInfo {
            index: out.len() as u32,
            name,
            vendor: Vendor::from_id(d.VendorId).label().to_string(),
            vendor_id: d.VendorId,
            device_id: d.DeviceId,
            subsys_id: d.SubSysId,
            revision: d.Revision,
            vram_mb: dedicated.max(reg_memory.unwrap_or(0)) / (1024 * 1024),
            shared_mb: d.SharedSystemMemory as u64 / (1024 * 1024),
            driver_version,
            driver_date,
            driver_provider,
            location: dev.as_ref().and_then(|x| x.location).or(address).map(|(b, dv, f)| format!("Bus {b}, device {dv}, function {f}")),
            pci_bus: dev.as_ref().and_then(|x| x.location).or(address).map(|(b, _, _)| b),
            link,
            max_link,
            integrated,
            luid,
        });
    }
    out.sort_by_key(|g| g.integrated);
    for (i, g) in out.iter_mut().enumerate() {
        g.index = i as u32;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pci_ids() {
        let id = parse_pci_id("VEN_1002&DEV_744C&SUBSYS_53041849&REV_C8").unwrap();
        assert_eq!(id, PciId { vendor: 0x1002, device: 0x744C, subsys: 0x5304_1849, rev: 0xC8 });
        let id = parse_pci_id(r"PCI\VEN_10DE&DEV_2684&SUBSYS_16F110DE&REV_A1\4&1234&0&0008").unwrap();
        assert_eq!((id.vendor, id.device), (0x10DE, 0x2684));
        assert_eq!(parse_pci_id("ROOT_HUB30"), None);
        assert_eq!(parse_pci_id("VEN_XYZ&DEV_1"), None);
    }

    #[test]
    fn processor_graphics_or_card() {
        const MB: u64 = 1 << 20;
        assert!(processor_graphics(0x1002, "AMD Radeon(TM) Graphics", 512 * MB));
        assert!(processor_graphics(0x1002, "AMD Radeon 780M Graphics", 4096 * MB));
        assert!(!processor_graphics(0x1002, "AMD Radeon RX 7900 XTX", 24_560 * MB));
        assert!(!processor_graphics(0x1002, "AMD Radeon RX 6500 XT Graphics", 4096 * MB));
        assert!(processor_graphics(0x8086, "Intel(R) UHD Graphics 770", 128 * MB));
        assert!(processor_graphics(0x8086, "Intel(R) Arc(TM) Graphics", 128 * MB));
        assert!(!processor_graphics(0x8086, "Intel(R) Arc(TM) B580 Graphics", 12_000 * MB));
        assert!(!processor_graphics(0x10DE, "NVIDIA GeForce GT 710", 512 * MB));
    }

    #[test]
    fn locations() {
        assert_eq!(parse_location("@System32\\drivers\\pci.sys,#65536;PCI bus %1, device %2, function %3;(3,0,0)"), Some((3, 0, 0)));
        assert_eq!(parse_location("PCI bus 19, device 0, function 1"), Some((19, 0, 1)));
        assert_eq!(parse_location("Internal"), None);
    }

    #[test]
    fn links_luids_and_dates() {
        assert_eq!(link_text(4, 16).as_deref(), Some("PCIe 4.0 x16"));
        assert_eq!(link_text(4, 0), None);
        assert_eq!(link_text(9, 16), None);
        assert_eq!(luid_key(0, 0xD1B4), "luid_0x00000000_0x0000d1b4");
        assert_eq!(luid_key(-1, 1), "luid_0xffffffff_0x00000001");
        assert_eq!(driver_date("11-18-2026"), "2026-11-18");
    }

    /// Reads this PC: `cargo test hardware::gpus -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn lists_this_pc() {
        for g in list() {
            println!("{g:#?}");
        }
    }
}
