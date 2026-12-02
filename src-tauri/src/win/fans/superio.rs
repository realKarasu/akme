//! The motherboard's Super I/O chip, reached through PawnIO's signed LpcIO module.
//!
//! Detection follows LibreHardwareMonitor (LpcIO.cs and LpcPort.cs, MPL-2.0): enter the
//! configuration mode on 0x2E or 0x4E, read the chip ID, find the hardware monitor's base
//! address, leave the configuration mode. Only the chips in the tables below are opened, and
//! only some of them may be written (see `Writable`).

use super::super::hardware::pawnio::{OpenError, PawnIo};
use super::{ite::Ite, nuvoton::Nuvoton};
use std::path::Path;
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};

pub const MODULE_FILE: &str = "LpcIO.bin";

const CHIP_ID: u8 = 0x20;
const CHIP_REVISION: u8 = 0x21;
const DEVICE_SELECT: u8 = 0x07;
const BASE_ADDRESS: u8 = 0x60;
const NUVOTON_HWM_LDN: u8 = 0x0B;
pub(super) const NUVOTON_IO_SPACE_LOCK: u8 = 0x28;
const IT87_EC_LDN: u8 = 0x04;
const IT87_CONFIG_CONTROL: u8 = 0x02;

/// What one chip lets Akmē do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writable {
    /// Known chip, known register map: fan duty can be set and is restored after.
    Yes,
    /// Known chip, but Akmē only reads it.
    ReadOnly,
}

/// The Nuvoton chips Akmē knows, by (chip ID, revision). Matches LibreHardwareMonitor's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NuvotonChip {
    Nct6771F,
    Nct6776F,
    Nct6779D,
    Nct6791D,
    Nct6792D,
    Nct6792DA,
    Nct6793D,
    Nct6795D,
    Nct6796D,
    Nct6796DR,
    Nct6797D,
    Nct6798D,
    Nct6799D,
    Nct6701D,
    Nct6683D,
    Nct6686D,
    Nct6687D,
    Nct610XD,
}

impl NuvotonChip {
    pub fn from_id(id: u8, revision: u8) -> Option<NuvotonChip> {
        use NuvotonChip::*;
        Some(match (id, revision) {
            (0xB4, r) if r & 0xF0 == 0x70 => Nct6771F,
            (0xC3, r) if r & 0xF0 == 0x30 => Nct6776F,
            (0xC5, r) if r & 0xF0 == 0x60 => Nct6779D,
            (0xC8, 0x03) => Nct6791D,
            (0xC9, 0x11) => Nct6792D,
            (0xC9, 0x13) => Nct6792DA,
            (0xD1, 0x21) => Nct6793D,
            (0xD3, 0x52) => Nct6795D,
            (0xD4, 0x23) => Nct6796D,
            (0xD4, 0x2A) => Nct6796DR,
            (0xD4, 0x51) => Nct6797D,
            (0xD4, 0x2B) => Nct6798D,
            (0xD4, 0x40) | (0xD4, 0x41) => Nct6686D,
            (0xD5, 0x92) => Nct6687D,
            (0xD8, 0x02) => Nct6799D,
            (0xD8, 0x06) => Nct6701D,
            (0xC7, 0x32) => Nct6683D,
            (0xC4, 0x50) => Nct610XD,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        use NuvotonChip::*;
        match self {
            Nct6771F => "Nuvoton NCT6771F",
            Nct6776F => "Nuvoton NCT6776F",
            Nct6779D => "Nuvoton NCT6779D",
            Nct6791D => "Nuvoton NCT6791D",
            Nct6792D => "Nuvoton NCT6792D",
            Nct6792DA => "Nuvoton NCT6792D-A",
            Nct6793D => "Nuvoton NCT6793D",
            Nct6795D => "Nuvoton NCT6795D",
            Nct6796D => "Nuvoton NCT6796D",
            Nct6796DR => "Nuvoton NCT6796D-R",
            Nct6797D => "Nuvoton NCT6797D",
            Nct6798D => "Nuvoton NCT6798D",
            Nct6799D => "Nuvoton NCT6799D",
            Nct6701D => "Nuvoton NCT6701D",
            Nct6683D => "Nuvoton NCT6683D",
            Nct6686D => "Nuvoton NCT6686D",
            Nct6687D => "Nuvoton NCT6687D",
            Nct610XD => "Nuvoton NCT610X",
        }
    }

    /// Only the chips with the classic bank select register map, the one Akmē implements.
    /// The NCT6683D, 6686D and 6687D talk through an embedded controller page interface, and
    /// the NCT610X and NCT6701D use other maps: Akmē leaves them alone.
    pub fn supported(self) -> bool {
        use NuvotonChip::*;
        !matches!(self, Nct6683D | Nct6686D | Nct6687D | Nct610XD | Nct6701D)
    }

    /// Chips whose hardware monitor I/O space can be locked by the firmware (config register 0x28 bit 4).
    pub fn has_io_space_lock(self) -> bool {
        use NuvotonChip::*;
        matches!(self, Nct6791D | Nct6792D | Nct6792DA | Nct6793D | Nct6795D | Nct6796D | Nct6796DR | Nct6797D | Nct6798D | Nct6799D)
    }
}

/// The ITE chips Akmē knows, by chip ID. Matches LibreHardwareMonitor's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IteChip {
    It8613E,
    It8620E,
    It8625E,
    It8628E,
    It8631E,
    It8638E,
    It8655E,
    It8665E,
    It8686E,
    It8688E,
    It8689E,
    It8696E,
    It8705F,
    It8712F,
    It8716F,
    It8718F,
    It8720F,
    It8721F,
    It8726F,
    It8728F,
    It8771E,
    It8772E,
    It8790E,
    It8792E,
    It87952E,
}

impl IteChip {
    pub fn from_id(id: u16) -> Option<IteChip> {
        use IteChip::*;
        Some(match id {
            0x8613 => It8613E,
            0x8620 => It8620E,
            0x8625 => It8625E,
            0x8628 => It8628E,
            0x8631 => It8631E,
            0x8638 => It8638E,
            0x8655 => It8655E,
            0x8665 => It8665E,
            0x8686 => It8686E,
            0x8688 => It8688E,
            0x8689 => It8689E,
            0x8696 => It8696E,
            0x8705 => It8705F,
            0x8712 => It8712F,
            0x8716 => It8716F,
            0x8718 => It8718F,
            0x8720 => It8720F,
            0x8721 => It8721F,
            0x8726 => It8726F,
            0x8728 => It8728F,
            0x8771 => It8771E,
            0x8772 => It8772E,
            0x8790 => It8790E,
            0x8733 => It8792E,
            0x8695 => It87952E,
            _ => return None,
        })
    }

    pub fn name(self) -> String {
        let n = format!("{self:?}");
        // "It8686E" reads "ITE IT8686E".
        format!("ITE {}", n.to_uppercase())
    }

    /// The second chip some Gigabyte boards put on 0x4E. Akmē only reads those.
    pub fn is_secondary(self) -> bool {
        matches!(self, IteChip::It8790E | IteChip::It8792E | IteChip::It87952E)
    }
}

/// What a chip's hardware monitor shows at one moment. None means the chip does not say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChipReading {
    pub temps: Vec<(String, Option<f32>)>,
    pub fans: Vec<Option<f32>>,
    /// Duty of each fan output in percent.
    pub controls: Vec<Option<f32>>,
}

/// One opened Super I/O chip.
pub trait SuperIo: Send {
    fn name(&self) -> String;
    fn writable(&self) -> Writable;
    fn read(&mut self) -> ChipReading;
    /// Sets one output to a fixed duty, saving the chip's own settings first.
    fn set_manual(&mut self, index: usize, percent: f32) -> Result<(), String>;
    /// Gives one output back to the chip, with the settings saved before the first write.
    fn restore(&mut self, index: usize);
    fn restore_all(&mut self);
}

/// The mutex every monitoring tool takes around Super I/O access, so register sequences do
/// not interleave. A timeout goes ahead without it, like LibreHardwareMonitor.
pub struct IsaLock(Option<HANDLE>);

impl IsaLock {
    pub fn take() -> IsaLock {
        unsafe {
            let Ok(m) = CreateMutexW(None, false, w!(r"Global\Access_ISABUS.HTP.Method")) else { return IsaLock(None) };
            let r = WaitForSingleObject(m, 100).0;
            if r == 0 || r == 0x80 {
                IsaLock(Some(m))
            } else {
                let _ = CloseHandle(m);
                IsaLock(None)
            }
        }
    }
}

impl Drop for IsaLock {
    fn drop(&mut self) {
        if let Some(m) = self.0 {
            unsafe {
                let _ = ReleaseMutex(m);
                let _ = CloseHandle(m);
            }
        }
    }
}

/// One PawnIO handle with LpcIO loaded and one slot (0x2E or 0x4E) selected. The module keeps
/// its allowed port list per handle, so each slot has its own.
pub struct Port {
    io: PawnIo,
    pub register: u16,
}

impl Port {
    fn open(blob: &[u8], slot: u64) -> Result<Port, OpenError> {
        let io = PawnIo::open()?;
        io.load(blob).map_err(OpenError::Other)?;
        io.execute("ioctl_select_slot", &[slot], 0).map_err(OpenError::Other)?;
        Ok(Port { io, register: if slot == 0 { 0x2E } else { 0x4E } })
    }

    pub fn inb(&self, port: u16) -> u8 {
        self.io.execute("ioctl_pio_inb", &[u64::from(port)], 1).ok().and_then(|v| v.first().copied()).unwrap_or(0xFF) as u8
    }

    pub fn outb(&self, port: u16, value: u8) -> bool {
        self.io.execute("ioctl_pio_outb", &[u64::from(port), u64::from(value)], 0).is_ok()
    }

    pub(super) fn cfg_read(&self, reg: u8) -> u8 {
        self.io.execute("ioctl_superio_inb", &[u64::from(reg)], 1).ok().and_then(|v| v.first().copied()).unwrap_or(0xFF) as u8
    }

    fn cfg_read_word(&self, reg: u8) -> u16 {
        self.io.execute("ioctl_superio_inw", &[u64::from(reg)], 1).ok().and_then(|v| v.first().copied()).unwrap_or(0xFFFF) as u16
    }

    pub(super) fn cfg_write(&self, reg: u8, value: u8) {
        let _ = self.io.execute("ioctl_superio_outb", &[u64::from(reg), u64::from(value)], 0);
    }

    fn find_bars(&self) -> bool {
        self.io.execute("ioctl_find_bars", &[], 0).is_ok()
    }

    fn select(&self, ldn: u8) {
        self.cfg_write(DEVICE_SELECT, ldn);
    }

    pub(super) fn nuvoton_enter(&self) {
        self.outb(self.register, 0x87);
        self.outb(self.register, 0x87);
    }

    pub(super) fn nuvoton_exit(&self) {
        self.outb(self.register, 0xAA);
    }

    fn it87_enter(&self) {
        self.outb(self.register, 0x87);
        self.outb(self.register, 0x01);
        self.outb(self.register, 0x55);
        self.outb(self.register, if self.register == 0x4E { 0xAA } else { 0x55 });
    }

    fn it87_exit(&self) {
        // The secondary chip on 0x4E stays in configuration mode, as LibreHardwareMonitor leaves it.
        if self.register != 0x4E {
            self.outb(self.register, IT87_CONFIG_CONTROL);
            self.outb(self.register + 1, 0x02);
        }
    }

    /// The base address of the selected logical device, read twice 1 ms apart.
    fn base_address(&self) -> Option<u16> {
        let a = self.cfg_read_word(BASE_ADDRESS);
        std::thread::sleep(std::time::Duration::from_millis(1));
        let b = self.cfg_read_word(BASE_ADDRESS);
        (a == b).then_some(a)
    }
}

/// A hardware monitor base address the chip can really have.
pub fn valid_base(address: u16) -> bool {
    address >= 0x100 && address & 0xF007 == 0
}

/// A chip that was found but is not opened, for the page to name.
#[derive(Clone, Debug, PartialEq)]
pub struct Skipped {
    pub name: String,
    pub reason: String,
}

/// Why no chip could be reached.
pub enum DetectError {
    NoDriver,
    NoModule,
    NotAdmin,
    Other(String),
}

/// Finds the Super I/O chips. Only reads, apart from what LibreHardwareMonitor also writes to
/// detect: the configuration mode sequences, the logical device select and, on Nuvoton chips
/// whose firmware locked it, the hardware monitor I/O space lock.
/// The chips opened, and those found but left closed.
pub type Detected = (Vec<Box<dyn SuperIo>>, Vec<Skipped>);

pub fn detect(modules: Option<&Path>, admin: bool) -> Result<Detected, DetectError> {
    if !admin {
        return Err(DetectError::NotAdmin);
    }
    if !PawnIo::installed() {
        return Err(DetectError::NoDriver);
    }
    let blob = modules.map(|d| d.join(MODULE_FILE)).and_then(|p| std::fs::read(p).ok()).ok_or(DetectError::NoModule)?;
    let mut chips: Vec<Box<dyn SuperIo>> = Vec::new();
    let mut skipped = Vec::new();
    for slot in 0..2u64 {
        let port = match Port::open(&blob, slot) {
            Ok(p) => p,
            Err(OpenError::Missing) => return Err(DetectError::NoDriver),
            Err(OpenError::Denied) => return Err(DetectError::NotAdmin),
            Err(OpenError::Other(e)) => return Err(DetectError::Other(e)),
        };
        let lock = IsaLock::take();
        let found = detect_nuvoton(port, &mut skipped).or_else(|port| detect_ite(port, &mut skipped));
        drop(lock);
        if let Ok(chip) = found {
            chips.push(chip);
        }
    }
    Ok((chips, skipped))
}

fn detect_nuvoton(port: Port, skipped: &mut Vec<Skipped>) -> Result<Box<dyn SuperIo>, Port> {
    port.nuvoton_enter();
    let id = port.cfg_read(CHIP_ID);
    let revision = port.cfg_read(CHIP_REVISION);
    let Some(chip) = NuvotonChip::from_id(id, revision) else {
        if id != 0 && id != 0xFF {
            port.nuvoton_exit();
        }
        return Err(port);
    };
    if !chip.supported() {
        port.nuvoton_exit();
        skipped.push(Skipped {
            name: chip.name().into(),
            reason: "This chip talks through an interface Akmē does not support yet, so Akmē leaves it alone.".into(),
        });
        return Err(port);
    }
    port.find_bars();
    port.select(NUVOTON_HWM_LDN);
    let address = port.base_address();
    let lock = port.cfg_read(NUVOTON_IO_SPACE_LOCK);
    port.nuvoton_exit();
    let Some(address) = address.map(|a| if a & 0x07 == 0x05 { a & 0xFFF8 } else { a }).filter(|a| valid_base(*a)) else {
        skipped.push(Skipped { name: chip.name().into(), reason: "Its hardware monitor address could not be read.".into() });
        return Err(port);
    };
    let nct = Nuvoton::new(port, chip, address);
    if !nct.vendor_ok() && chip.has_io_space_lock() && lock & 0x10 != 0 {
        // The firmware locked the hardware monitor I/O space: clear the lock, as LibreHardwareMonitor does.
        let p = nct.port();
        p.nuvoton_enter();
        p.cfg_write(NUVOTON_IO_SPACE_LOCK, lock & !0x10);
        p.nuvoton_exit();
    }
    if !nct.vendor_ok() {
        skipped.push(Skipped { name: chip.name().into(), reason: "The chip did not answer with the Nuvoton vendor ID.".into() });
        return Err(nct.into_port());
    }
    Ok(Box::new(nct))
}

fn detect_ite(port: Port, skipped: &mut Vec<Skipped>) -> Result<Box<dyn SuperIo>, Port> {
    // A secondary chip on 0x4E that already answers is left as it is: entering again confuses the IT8792E.
    let mut id = if port.register == 0x4E { port.cfg_read_word(CHIP_ID) } else { 0xFFFF };
    if id == 0xFFFF {
        port.it87_enter();
        id = port.cfg_read_word(CHIP_ID);
    }
    let Some(chip) = IteChip::from_id(id) else {
        if id != 0 && id != 0xFFFF {
            port.it87_exit();
        }
        return Err(port);
    };
    port.find_bars();
    port.select(IT87_EC_LDN);
    let address = port.base_address();
    let version = port.cfg_read(0x22) & 0x0F;
    port.it87_exit();
    let Some(address) = address.filter(|a| valid_base(*a)) else {
        skipped.push(Skipped { name: chip.name(), reason: "Its environment controller address could not be read.".into() });
        return Err(port);
    };
    match Ite::new(port, chip, address, version) {
        Ok(ite) => Ok(Box::new(ite)),
        Err(port) => {
            skipped.push(Skipped { name: chip.name(), reason: "The chip did not answer with the ITE vendor ID.".into() });
            Err(port)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nuvoton_ids_match_libre_hardware_monitor() {
        use NuvotonChip::*;
        assert_eq!(NuvotonChip::from_id(0xB4, 0x73), Some(Nct6771F));
        assert_eq!(NuvotonChip::from_id(0xC3, 0x33), Some(Nct6776F));
        assert_eq!(NuvotonChip::from_id(0xC5, 0x62), Some(Nct6779D));
        assert_eq!(NuvotonChip::from_id(0xC8, 0x03), Some(Nct6791D));
        assert_eq!(NuvotonChip::from_id(0xC9, 0x11), Some(Nct6792D));
        assert_eq!(NuvotonChip::from_id(0xC9, 0x13), Some(Nct6792DA));
        assert_eq!(NuvotonChip::from_id(0xD1, 0x21), Some(Nct6793D));
        assert_eq!(NuvotonChip::from_id(0xD3, 0x52), Some(Nct6795D));
        assert_eq!(NuvotonChip::from_id(0xD4, 0x23), Some(Nct6796D));
        assert_eq!(NuvotonChip::from_id(0xD4, 0x2A), Some(Nct6796DR));
        assert_eq!(NuvotonChip::from_id(0xD4, 0x51), Some(Nct6797D));
        assert_eq!(NuvotonChip::from_id(0xD4, 0x2B), Some(Nct6798D));
        assert_eq!(NuvotonChip::from_id(0xD8, 0x02), Some(Nct6799D));
        assert_eq!(NuvotonChip::from_id(0xD4, 0x40), Some(Nct6686D));
        assert_eq!(NuvotonChip::from_id(0xD5, 0x92), Some(Nct6687D));
        assert_eq!(NuvotonChip::from_id(0xD4, 0x99), None);
        assert_eq!(NuvotonChip::from_id(0xFF, 0xFF), None);
    }

    #[test]
    fn only_bank_select_nuvoton_chips_are_supported() {
        assert!(NuvotonChip::Nct6798D.supported());
        assert!(NuvotonChip::Nct6771F.supported());
        assert!(!NuvotonChip::Nct6687D.supported());
        assert!(!NuvotonChip::Nct6686D.supported());
        assert!(!NuvotonChip::Nct6683D.supported());
        assert!(!NuvotonChip::Nct6701D.supported());
    }

    #[test]
    fn ite_ids_match_libre_hardware_monitor() {
        assert_eq!(IteChip::from_id(0x8686), Some(IteChip::It8686E));
        assert_eq!(IteChip::from_id(0x8689), Some(IteChip::It8689E));
        assert_eq!(IteChip::from_id(0x8733), Some(IteChip::It8792E));
        assert_eq!(IteChip::from_id(0x8695), Some(IteChip::It87952E));
        assert_eq!(IteChip::from_id(0x8883), None);
        assert_eq!(IteChip::from_id(0xFFFF), None);
        assert_eq!(IteChip::It8686E.name(), "ITE IT8686E");
        assert!(IteChip::It8792E.is_secondary());
        assert!(!IteChip::It8688E.is_secondary());
    }

    #[test]
    fn base_addresses_are_checked() {
        assert!(valid_base(0x290));
        assert!(valid_base(0xA40));
        assert!(!valid_base(0x0));
        assert!(!valid_base(0xFFFF));
        assert!(!valid_base(0x295));
        assert!(!valid_base(0x80));
    }
}
