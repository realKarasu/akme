//! Nuvoton NCT677x and NCT679x hardware monitors with the classic bank select register map.
//!
//! Register addresses and the manual mode sequence follow LibreHardwareMonitor's Nct677X.cs
//! (MPL-2.0), reimplemented here: the chip is reached through an address port (base + 5) and
//! a data port (base + 6), with register 0x4E selecting the bank of a 12-bit address.

use super::superio::{ChipReading, IsaLock, NuvotonChip, Port, SuperIo, Writable, NUVOTON_IO_SPACE_LOCK};

const ADDRESS_OFFSET: u16 = 5;
const DATA_OFFSET: u16 = 6;
const BANK_SELECT: u8 = 0x4E;
const VENDOR_HIGH: u16 = 0x804F;
const VENDOR_LOW: u16 = 0x004F;
const NUVOTON_VENDOR: u16 = 0x5CA3;

const PWM_COMMAND: [u16; 7] = [0x109, 0x209, 0x309, 0x809, 0x909, 0xA09, 0xB09];
const CONTROL_MODE: [u16; 7] = [0x102, 0x202, 0x302, 0x802, 0x902, 0xA02, 0xB02];
const PWM_OUT: [u16; 7] = [0x001, 0x003, 0x011, 0x013, 0x015, 0x017, 0x029];
const PWM_OUT_NEW: [u16; 7] = [0x001, 0x003, 0x011, 0x013, 0x015, 0xA09, 0xB09];
/// Fan count registers of the NCT6779D and later (13-bit counter, high byte then low 5 bits).
const FAN_COUNT: [u16; 7] = [0x4B0, 0x4B2, 0x4B4, 0x4B6, 0x4B8, 0x4BA, 0x4CC];
const MIN_FAN_COUNT: u16 = 0x15;
const MAX_FAN_COUNT: u16 = 0x1FFF;

/// Number of (fans, fan outputs) of each chip, as LibreHardwareMonitor counts them.
pub fn counts(chip: NuvotonChip) -> (usize, usize) {
    use NuvotonChip::*;
    match chip {
        Nct6771F => (4, 3),
        Nct6776F => (5, 3),
        Nct6779D => (5, 5),
        Nct6791D | Nct6792D | Nct6792DA | Nct6793D | Nct6795D | Nct6796D => (6, 6),
        Nct6796DR | Nct6797D | Nct6798D | Nct6799D => (7, 7),
        _ => (0, 0),
    }
}

/// The registers holding the duty each output really drives.
pub fn pwm_out_registers(chip: NuvotonChip) -> &'static [u16; 7] {
    use NuvotonChip::*;
    if matches!(chip, Nct6797D | Nct6798D | Nct6799D) {
        &PWM_OUT_NEW
    } else {
        &PWM_OUT
    }
}

/// RPM from a 13-bit fan count. None means the counter is too small to trust.
pub fn rpm_from_count(count: u16) -> Option<f32> {
    if count >= MAX_FAN_COUNT {
        Some(0.0)
    } else if count >= MIN_FAN_COUNT {
        Some(1.35e6 / f32::from(count))
    } else {
        None
    }
}

/// Duty register value (0 to 255) for a percentage.
pub fn duty(percent: f32) -> u8 {
    (percent.clamp(0.0, 100.0) * 2.55).round() as u8
}

fn is_new_family(chip: NuvotonChip) -> bool {
    !matches!(chip, NuvotonChip::Nct6771F | NuvotonChip::Nct6776F)
}

/// A temperature byte, kept when it looks like a real reading.
fn temp(value: f32) -> Option<f32> {
    (value > 0.0 && value <= 125.0).then_some(value)
}

pub struct Nuvoton {
    /// Taken out only by `into_port`, before anything was written.
    port: Option<Port>,
    chip: NuvotonChip,
    address: u16,
    /// (control mode, duty command) of each output before Akmē's first write.
    saved: Vec<Option<(u8, u8)>>,
}

impl Nuvoton {
    pub fn new(port: Port, chip: NuvotonChip, address: u16) -> Nuvoton {
        Nuvoton { port: Some(port), chip, address, saved: vec![None; counts(chip).1] }
    }

    pub fn port(&self) -> &Port {
        self.port.as_ref().expect("port")
    }

    pub fn into_port(mut self) -> Port {
        self.port.take().expect("port")
    }

    fn read_byte(&self, reg: u16) -> u8 {
        let p = self.port();
        let [bank, index] = reg.to_be_bytes();
        p.outb(self.address + ADDRESS_OFFSET, BANK_SELECT);
        p.outb(self.address + DATA_OFFSET, bank);
        p.outb(self.address + ADDRESS_OFFSET, index);
        p.inb(self.address + DATA_OFFSET)
    }

    fn write_byte(&self, reg: u16, value: u8) -> bool {
        let p = self.port();
        let [bank, index] = reg.to_be_bytes();
        p.outb(self.address + ADDRESS_OFFSET, BANK_SELECT)
            && p.outb(self.address + DATA_OFFSET, bank)
            && p.outb(self.address + ADDRESS_OFFSET, index)
            && p.outb(self.address + DATA_OFFSET, value)
    }

    pub fn vendor_ok(&self) -> bool {
        let _lock = IsaLock::take();
        (u16::from(self.read_byte(VENDOR_HIGH)) << 8 | u16::from(self.read_byte(VENDOR_LOW))) == NUVOTON_VENDOR
    }

    /// Some firmwares lock the hardware monitor I/O space again after sleep. LibreHardwareMonitor
    /// checks on every update and clears the lock when the vendor ID stops answering.
    fn unlock_if_needed(&self) -> bool {
        if self.vendor_ok() {
            return true;
        }
        if !self.chip.has_io_space_lock() {
            return false;
        }
        {
            let _lock = IsaLock::take();
            let p = self.port();
            p.nuvoton_enter();
            let v = p.cfg_read(NUVOTON_IO_SPACE_LOCK);
            if v & 0x10 != 0 {
                p.cfg_write(NUVOTON_IO_SPACE_LOCK, v & !0x10);
            }
            p.nuvoton_exit();
        }
        self.vendor_ok()
    }

    fn read_temps(&self) -> Vec<(String, Option<f32>)> {
        if is_new_family(self.chip) {
            // Fixed source registers: signed whole degrees.
            [
                ("System", 0x490),
                ("CPU socket", 0x491),
                ("Auxiliary 0", 0x492),
                ("Auxiliary 1", 0x493),
                ("Auxiliary 2", 0x494),
                ("Auxiliary 3", 0x495),
            ]
            .into_iter()
            .map(|(name, reg)| (name.to_string(), temp(f32::from(self.read_byte(reg) as i8))))
            .collect()
        } else {
            // Source selected registers with a half degree in bit 7 of the next one.
            [("Sensor 1", 0x073, 0x074), ("Sensor 2", 0x075, 0x076), ("Sensor 3", 0x077, 0x078)]
                .into_iter()
                .map(|(name, reg, half)| {
                    let whole = f32::from(self.read_byte(reg) as i8);
                    let half = if self.read_byte(half) & 0x80 != 0 { 0.5 } else { 0.0 };
                    (name.to_string(), temp(whole + half))
                })
                .collect()
        }
    }

    fn read_fans(&self) -> Vec<Option<f32>> {
        let (fans, _) = counts(self.chip);
        (0..fans)
            .map(|i| {
                if is_new_family(self.chip) {
                    let high = u16::from(self.read_byte(FAN_COUNT[i]));
                    let low = u16::from(self.read_byte(FAN_COUNT[i] + 1));
                    rpm_from_count(high << 5 | (low & 0x1F))
                } else {
                    // 16-bit RPM registers.
                    let reg = 0x656 + ((i as u16) << 1);
                    let rpm = u16::from(self.read_byte(reg)) << 8 | u16::from(self.read_byte(reg + 1));
                    let min = (1.35e6 / f32::from(if self.chip == NuvotonChip::Nct6771F { 0xFFFFu16 } else { 0x1FFF })) as u16;
                    Some(if rpm > min { f32::from(rpm) } else { 0.0 })
                }
            })
            .collect()
    }
}

impl SuperIo for Nuvoton {
    fn name(&self) -> String {
        self.chip.name().to_string()
    }

    fn writable(&self) -> Writable {
        if self.chip.supported() {
            Writable::Yes
        } else {
            Writable::ReadOnly
        }
    }

    fn read(&mut self) -> ChipReading {
        if !self.unlock_if_needed() {
            return ChipReading::default();
        }
        let _lock = IsaLock::take();
        let (_, controls) = counts(self.chip);
        let out = pwm_out_registers(self.chip);
        ChipReading {
            temps: self.read_temps(),
            fans: self.read_fans(),
            controls: (0..controls).map(|i| Some(f32::from(self.read_byte(out[i])) / 2.55)).collect(),
        }
    }

    fn set_manual(&mut self, index: usize, percent: f32) -> Result<(), String> {
        if self.writable() != Writable::Yes {
            return Err("Akmē only reads this chip.".into());
        }
        if index >= self.saved.len() {
            return Err("This fan output does not exist on the chip.".into());
        }
        if !self.unlock_if_needed() {
            return Err("The chip stopped answering.".into());
        }
        let _lock = IsaLock::take();
        if self.saved[index].is_none() {
            self.saved[index] = Some((self.read_byte(CONTROL_MODE[index]), self.read_byte(PWM_COMMAND[index])));
        }
        let (mode, _) = self.saved[index].unwrap_or_default();
        let value = duty(percent);
        // Mode 0 (bits 7 to 4) is manual. The low nibble is kept as the firmware set it.
        let ok = self.write_byte(CONTROL_MODE[index], mode & 0x0F) && self.write_byte(PWM_COMMAND[index], value);
        if !ok || self.read_byte(PWM_COMMAND[index]) != value {
            return Err("The chip did not take the new duty.".into());
        }
        Ok(())
    }

    fn restore(&mut self, index: usize) {
        let Some(Some((mode, command))) = self.saved.get(index).copied() else { return };
        if self.port.is_none() {
            return;
        }
        let _lock = IsaLock::take();
        self.write_byte(CONTROL_MODE[index], mode);
        self.write_byte(PWM_COMMAND[index], command);
        self.saved[index] = None;
    }

    fn restore_all(&mut self) {
        for i in 0..self.saved.len() {
            self.restore(i);
        }
    }
}

impl Drop for Nuvoton {
    fn drop(&mut self) {
        self.restore_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_match_libre_hardware_monitor() {
        assert_eq!(counts(NuvotonChip::Nct6771F), (4, 3));
        assert_eq!(counts(NuvotonChip::Nct6776F), (5, 3));
        assert_eq!(counts(NuvotonChip::Nct6779D), (5, 5));
        assert_eq!(counts(NuvotonChip::Nct6795D), (6, 6));
        assert_eq!(counts(NuvotonChip::Nct6798D), (7, 7));
        assert_eq!(counts(NuvotonChip::Nct6687D), (0, 0));
    }

    #[test]
    fn newer_chips_read_duty_from_other_registers() {
        assert_eq!(pwm_out_registers(NuvotonChip::Nct6798D)[5], 0xA09);
        assert_eq!(pwm_out_registers(NuvotonChip::Nct6795D)[5], 0x017);
        assert_eq!(PWM_COMMAND.len(), CONTROL_MODE.len());
    }

    #[test]
    fn fan_counts_become_rpm() {
        assert_eq!(rpm_from_count(0x1FFF), Some(0.0));
        assert_eq!(rpm_from_count(0x10), None);
        let rpm = rpm_from_count(1350).unwrap();
        assert!((rpm - 1000.0).abs() < 0.01);
    }

    #[test]
    fn percent_becomes_duty() {
        assert_eq!(duty(0.0), 0);
        assert_eq!(duty(100.0), 255);
        assert_eq!(duty(50.0), 128);
        assert_eq!(duty(150.0), 255);
        assert_eq!(duty(-5.0), 0);
    }
}
