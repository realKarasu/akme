//! Monitor list and per-monitor gamma ramps (GDI).

use crate::gamma::Ramp;
use crate::screens;
use crate::vibrance::Vendor;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DeleteDC, EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};

const MONITORINFOF_PRIMARY: u32 = 1;

pub use crate::screens::{MonitorInfo, MATRIX_VIBRANCE};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn info_for(hmon: HMONITOR) -> Option<MonitorInfo> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    let ok = unsafe { GetMonitorInfoW(hmon, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) };
    if !ok.as_bool() {
        return None;
    }
    let len = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
    let id = String::from_utf16_lossy(&info.szDevice[..len]);
    let r = info.monitorInfo.rcMonitor;
    let width = r.right - r.left;
    let height = r.bottom - r.top;
    Some(MonitorInfo {
        label: id.clone(),
        preferred_mode: None,
        id,
        x: r.left,
        y: r.top,
        width,
        height,
        primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        gpu: String::new(),
        vendor: Vendor::Generic,
        vibrance: MATRIX_VIBRANCE.to_string(),
    })
}

unsafe extern "system" fn enum_proc(hmon: HMONITOR, _hdc: HDC, _rect: *mut RECT, data: LPARAM) -> BOOL {
    let list = &mut *(data.0 as *mut Vec<MonitorInfo>);
    if let Some(m) = info_for(hmon) {
        list.push(m);
    }
    BOOL(1)
}

/// Resolve the monitor interface on this GDI output to its own EDID.
fn model(output: &str) -> Option<(String, Option<(u16, u16)>)> {
    use windows::Win32::Graphics::Gdi::{EnumDisplayDevicesW, DISPLAY_DEVICEW};
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

    let output = wide(output);
    let mut device = DISPLAY_DEVICEW::default();
    device.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
    if !unsafe { EnumDisplayDevicesW(PCWSTR(output.as_ptr()), 0, &mut device, 1) }.as_bool() {
        return None;
    }
    let path = String::from_utf16_lossy(&device.DeviceID);
    let mut parts = path.split('#');
    let product = parts.nth(1)?;
    let instance = parts.next()?;
    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(format!(r"SYSTEM\CurrentControlSet\Enum\DISPLAY\{product}\{instance}\Device Parameters")).ok()?;
    let edid = key.get_raw_value("EDID").ok()?.bytes;
    let base = edid.get(..128)?;
    if base[..8] != [0, 255, 255, 255, 255, 255, 255, 0] || base.iter().fold(0u8, |sum, b| sum.wrapping_add(*b)) != 0 {
        return None;
    }
    let d = &base[54..72];
    let preferred = (base[24] & 2 != 0 && (d[0] != 0 || d[1] != 0) && d[17] & 128 == 0).then(|| (
        u16::from(d[2]) | (u16::from(d[4] >> 4) << 8),
        u16::from(d[5]) | (u16::from(d[7] >> 4) << 8),
    ));
    let descriptors = base[54..126].chunks_exact(18);
    for d in descriptors {
        if d[..5] == [0, 0, 0, 0xfc, 0] {
            let name = std::str::from_utf8(&d[5..]).ok()?.trim_matches(|c: char| c.is_whitespace() || c == '\0');
            if !name.is_empty() {
                return Some((name.to_string(), preferred));
            }
        }
    }
    Some((product.to_string(), preferred))
}

/// Every active monitor, primary first, then left to right.
pub fn enumerate() -> Vec<MonitorInfo> {
    let mut list: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(enum_proc), LPARAM(&mut list as *mut _ as isize));
    }
    screens::sort(&mut list);
    // `\\.\DISPLAY17` only counts how often Windows set up an output since install
    // (driver updates, replugging), so screens are numbered in the order Akmē shows them.
    for (n, m) in list.iter_mut().enumerate() {
        (m.label, m.preferred_mode) = model(&m.id).unwrap_or_else(|| (format!("Display {}", n + 1), None));
    }
    list
}

/// The monitor that contains the point (or the nearest one).
pub fn monitor_at(x: i32, y: i32) -> Option<MonitorInfo> {
    let hmon = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    let id = info_for(hmon)?.id;
    enumerate().into_iter().find(|m| m.id == id)
}

struct Dc(HDC);

impl Dc {
    fn open(device: &str) -> Option<Dc> {
        let name = wide(device);
        let hdc = unsafe { CreateDCW(PCWSTR::null(), PCWSTR(name.as_ptr()), PCWSTR::null(), None) };
        if hdc.is_invalid() {
            None
        } else {
            Some(Dc(hdc))
        }
    }
}

impl Drop for Dc {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.0);
        }
    }
}

pub fn get_ramp(device: &str) -> Option<Ramp> {
    let dc = Dc::open(device)?;
    let mut ramp: Ramp = [[0u16; 256]; 3];
    let ok = unsafe { GetDeviceGammaRamp(dc.0, ramp.as_mut_ptr() as *mut core::ffi::c_void) };
    if ok.as_bool() {
        Some(ramp)
    } else {
        None
    }
}

pub fn set_ramp(device: &str, ramp: &Ramp) -> bool {
    let Some(dc) = Dc::open(device) else { return false };
    unsafe { SetDeviceGammaRamp(dc.0, ramp.as_ptr() as *const core::ffi::c_void).as_bool() }
}

/// Sets `target`, or the strongest part of it that Windows accepts (see `screens::best_effort`).
pub fn set_ramp_best_effort(device: &str, base: &Ramp, target: &Ramp) -> Option<f64> {
    screens::best_effort(|r| set_ramp(device, r), base, target)
}
