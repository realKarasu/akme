//! ITE IT86xx and IT87xx environment controllers.
//!
//! Register addresses and the software PWM sequence follow LibreHardwareMonitor's IT87XX.cs
//! (MPL-2.0), reimplemented here. The chip is reached through an address port (base + 5) and a
//! data port (base + 6). Only primary chips are written; the second chip some Gigabyte boards
//! put on 0x4E is shared with the board's embedded controller and stays read-only.

use super::superio::{ChipReading, IsaLock, IteChip, Port, SuperIo, Writable};

const ADDRESS_OFFSET: u16 = 5;
const DATA_OFFSET: u16 = 6;
const CONFIGURATION: u8 = 0x00;
const BANK: u8 = 0x06;
const FAN_16BIT: u8 = 0x0C;
const FAN_16BIT_ALT: u8 = 0x0B;
const FAN_DIVISOR: u8 = 0x0B;
const FAN_MAIN_CONTROL: u8 = 0x13;
const VENDOR_ID: u8 = 0x58;
const TEMPERATURE_BASE: u8 = 0x29;

const TACH_LOW: [u8; 6] = [0x0d, 0x0e, 0x0f, 0x80, 0x82, 0x4c];
const TACH_HIGH: [u8; 6] = [0x18, 0x19, 0x1a, 0x81, 0x83, 0x4d];
const TACH_LOW_ALT: [u8; 6] = [0x0d, 0x0e, 0x0f, 0x80, 0x82, 0x93];
const TACH_HIGH_ALT: [u8; 6] = [0x18, 0x19, 0x1a, 0x81, 0x83, 0x94];
const PWM_CONTROL: [u8; 6] = [0x15, 0x16, 0x17, 0x7f, 0xa7, 0xaf];
const PWM_CONTROL_ALT: [u8; 6] = [0x15, 0x16, 0x17, 0x1e, 0x1f, 0x92];
const PWM_EXT: [u8; 6] = [0x63, 0x6b, 0x73, 0x7b, 0xa3, 0xab];

/// Number of (temperatures, fans, fan outputs) of each chip, as LibreHardwareMonitor counts them.
pub fn counts(chip: IteChip) -> (usize, usize, usize) {
    use IteChip::*;
    match chip {
        It8613E => (4, 5, 4),
        It8625E => (3, 6, 6),
        It8628E | It8665E | It8689E | It8696E => (6, 6, 6),
        It8631E | It8638E => (2, 2, 2),
        It8686E => (7, 6, 5),
        It8688E => (6, 6, 5),
        It87952E | It8792E | It8705F => (3, 3, 3),
        It8655E => (6, 3, 3),
        It8620E => (3, 5, 5),
        _ => (3, 5, 3),
    }
}

/// Chips with the 8-bit extended duty registers.
pub fn has_ext(chip: IteChip) -> bool {
    use IteChip::*;
    matches!(
        chip,
        It8721F
            | It8728F
            | It8665E
            | It8686E
            | It8688E
            | It8689E
            | It87952E
            | It8628E
            | It8625E
            | It8620E
            | It8613E
            | It8792E
            | It8655E
            | It8631E
            | It8638E
            | It8696E
            | It8772E
    )
}

pub fn pwm_registers(chip: IteChip) -> &'static [u8; 6] {
    if matches!(chip, IteChip::It8665E | IteChip::It8625E) {
        &PWM_CONTROL_ALT
    } else {
        &PWM_CONTROL
    }
}

fn alt_sixth_fan(chip: IteChip) -> bool {
    matches!(chip, IteChip::It8665E | IteChip::It8625E)
}

fn needs_bank_zero(chip: IteChip) -> bool {
    matches!(chip, IteChip::It8665E | IteChip::It8655E)
}

/// RPM from a 16-bit tachometer count. None means too small to trust.
pub fn rpm_from_tach(value: u16) -> Option<f32> {
    if value <= 0x3f {
        None
    } else if value == 0xFFFF {
        Some(0.0)
    } else {
        Some(1.35e6 / (f32::from(value) * 2.0))
    }
}

/// Duty in percent read back from the control registers. None while the chip drives the fan itself.
pub fn control_percent(control: u8, ext: Option<u8>) -> Option<f32> {
    if control & 0x80 != 0 {
        return None;
    }
    Some(match ext {
        Some(e) => (f32::from(e) * 100.0 / 255.0).round(),
        None => (f32::from(control & 0x7F) * 100.0 / 127.0).round(),
    })
}

/// What one output looked like before Akmē's first write.
#[derive(Clone, Copy, Debug)]
struct Saved {
    control: u8,
    /// Bit `index` of the main control register, for the first three outputs.
    software_enabled: Option<bool>,
    ext: Option<u8>,
}

pub struct Ite {
    port: Option<Port>,
    chip: IteChip,
    address: u16,
    has_16bit: bool,
    fans_disabled: Vec<bool>,
    saved: Vec<Option<Saved>>,
}

impl Ite {
    /// Checks the vendor ID and the configuration register; gives the port back if they do not match.
    pub fn new(port: Port, chip: IteChip, address: u16, version: u8) -> Result<Ite, Port> {
        let (_, fans, controls) = counts(chip);
        let mut ite = Ite {
            port: Some(port),
            chip,
            address,
            has_16bit: (chip != IteChip::It8705F || version >= 3) && (chip != IteChip::It8712F || version >= 8),
            fans_disabled: vec![false; fans],
            saved: vec![None; controls],
        };
        let _lock = IsaLock::take();
        let vendor = ite.read_byte(VENDOR_ID);
        let config = ite.read_byte(CONFIGURATION);
        let config_ok = config.is_some_and(|c| c & 0x10 != 0) || (config.is_some() && matches!(chip, IteChip::It8655E | IteChip::It8665E));
        if !matches!(vendor, Some(0x90 | 0x7F)) || !config_ok {
            return Err(ite.port.take().expect("port"));
        }
        if ite.has_16bit {
            let Some(modes) = ite.read_byte(FAN_16BIT) else { return Err(ite.port.take().expect("port")) };
            if fans >= 5 {
                ite.fans_disabled[3] = modes & (1 << 4) == 0;
                ite.fans_disabled[4] = modes & (1 << 5) == 0;
            }
            if fans >= 6 {
                ite.fans_disabled[5] = if chip == IteChip::It8665E {
                    ite.read_byte(FAN_16BIT_ALT).is_some_and(|m| m & (1 << 3) == 0)
                } else {
                    modes & (1 << 2) == 0
                };
            }
        }
        Ok(ite)
    }

    fn port(&self) -> &Port {
        self.port.as_ref().expect("port")
    }

    /// One register, or None when the address port does not read back (the IT8688E never does).
    fn read_byte(&self, reg: u8) -> Option<u8> {
        let p = self.port();
        p.outb(self.address + ADDRESS_OFFSET, reg);
        let value = p.inb(self.address + DATA_OFFSET);
        (self.chip == IteChip::It8688E || p.inb(self.address + ADDRESS_OFFSET) == reg).then_some(value)
    }

    fn write_byte(&self, reg: u8, value: u8) -> bool {
        let p = self.port();
        let ok = p.outb(self.address + ADDRESS_OFFSET, reg) && p.outb(self.address + DATA_OFFSET, value);
        p.inb(self.address + ADDRESS_OFFSET);
        ok
    }

    /// Bank 0 again: some chips lose it after sleep and then read wrong temperatures.
    fn bank_zero(&self) {
        if needs_bank_zero(self.chip) {
            if let Some(v) = self.read_byte(BANK) {
                if v & 0x60 != 0 {
                    self.write_byte(BANK, v & 0x9F);
                }
            }
        }
    }

    fn read_fan(&self, i: usize) -> Option<f32> {
        if self.has_16bit {
            if self.fans_disabled[i] {
                return None;
            }
            let (low, high) = if alt_sixth_fan(self.chip) { (TACH_LOW_ALT, TACH_HIGH_ALT) } else { (TACH_LOW, TACH_HIGH) };
            let value = u16::from(self.read_byte(low[i])?) | u16::from(self.read_byte(high[i])?) << 8;
            rpm_from_tach(value)
        } else {
            let value = self.read_byte(TACH_LOW[i])?;
            let divisor = if i < 2 { 1u32 << ((self.read_byte(FAN_DIVISOR)? >> (3 * i)) & 0x7) } else { 2 };
            match value {
                0 => None,
                0xFF => Some(0.0),
                v => Some(1.35e6 / (f32::from(v) * divisor as f32)),
            }
        }
    }
}

impl SuperIo for Ite {
    fn name(&self) -> String {
        self.chip.name()
    }

    fn writable(&self) -> Writable {
        if self.chip.is_secondary() {
            Writable::ReadOnly
        } else {
            Writable::Yes
        }
    }

    fn read(&mut self) -> ChipReading {
        let _lock = IsaLock::take();
        self.bank_zero();
        let (temps, fans, controls) = counts(self.chip);
        let pwm = pwm_registers(self.chip);
        ChipReading {
            temps: (0..temps)
                .map(|i| {
                    let v = self.read_byte(TEMPERATURE_BASE + i as u8).map(|b| b as i8);
                    (format!("Sensor {}", i + 1), v.filter(|v| *v > 0 && *v < 127).map(f32::from))
                })
                .collect(),
            fans: (0..fans).map(|i| self.read_fan(i)).collect(),
            controls: (0..controls)
                .map(|i| {
                    let control = self.read_byte(pwm[i])?;
                    let ext = if has_ext(self.chip) && control & 0x80 == 0 { Some(self.read_byte(PWM_EXT[i])?) } else { None };
                    control_percent(control, ext)
                })
                .collect(),
        }
    }

    fn set_manual(&mut self, index: usize, percent: f32) -> Result<(), String> {
        if self.writable() != Writable::Yes {
            return Err("Akmē only reads this chip.".into());
        }
        if index >= self.saved.len() {
            return Err("This fan output does not exist on the chip.".into());
        }
        let _lock = IsaLock::take();
        self.bank_zero();
        let pwm = pwm_registers(self.chip);
        let ext = has_ext(self.chip);
        if self.saved[index].is_none() {
            let control = self.read_byte(pwm[index]).ok_or("The chip did not answer.")?;
            let software_enabled = if index < 3 {
                Some(self.read_byte(FAN_MAIN_CONTROL).ok_or("The chip did not answer.")? & (1 << index) != 0)
            } else {
                None
            };
            let ext_value = if ext { Some(self.read_byte(PWM_EXT[index]).ok_or("The chip did not answer.")?) } else { None };
            self.saved[index] = Some(Saved { control, software_enabled, ext: ext_value });
        }
        let saved = self.saved[index].expect("saved");
        let value = super::nuvoton::duty(percent);
        if saved.software_enabled == Some(false) {
            let main = self.read_byte(FAN_MAIN_CONTROL).ok_or("The chip did not answer.")?;
            self.write_byte(FAN_MAIN_CONTROL, main | (1 << index));
        }
        let ok = if ext {
            let control = if self.chip == IteChip::It8689E { 0x7F } else { saved.control & 0x7F };
            self.write_byte(pwm[index], control) && self.write_byte(PWM_EXT[index], value)
        } else {
            self.write_byte(pwm[index], value >> 1)
        };
        if !ok {
            return Err("The chip did not take the new duty.".into());
        }
        Ok(())
    }

    fn restore(&mut self, index: usize) {
        let Some(Some(saved)) = self.saved.get(index).copied() else { return };
        if self.port.is_none() {
            return;
        }
        let _lock = IsaLock::take();
        self.bank_zero();
        let pwm = pwm_registers(self.chip);
        self.write_byte(pwm[index], saved.control);
        if let Some(enabled) = saved.software_enabled {
            if let Some(main) = self.read_byte(FAN_MAIN_CONTROL) {
                if (main & (1 << index) != 0) != enabled {
                    self.write_byte(FAN_MAIN_CONTROL, main ^ (1 << index));
                }
            }
        }
        if let Some(ext) = saved.ext {
            self.write_byte(PWM_EXT[index], ext);
        }
        self.saved[index] = None;
    }

    fn restore_all(&mut self) {
        for i in 0..self.saved.len() {
            self.restore(i);
        }
    }
}

impl Drop for Ite {
    fn drop(&mut self) {
        self.restore_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_match_libre_hardware_monitor() {
        assert_eq!(counts(IteChip::It8686E), (7, 6, 5));
        assert_eq!(counts(IteChip::It8688E), (6, 6, 5));
        assert_eq!(counts(IteChip::It8689E), (6, 6, 6));
        assert_eq!(counts(IteChip::It8613E), (4, 5, 4));
        assert_eq!(counts(IteChip::It8655E), (6, 3, 3));
        assert_eq!(counts(IteChip::It8721F), (3, 5, 3));
    }

    #[test]
    fn register_tables() {
        assert_eq!(pwm_registers(IteChip::It8665E)[3], 0x1e);
        assert_eq!(pwm_registers(IteChip::It8686E)[3], 0x7f);
        assert!(has_ext(IteChip::It8686E));
        assert!(!has_ext(IteChip::It8712F));
        assert!(!has_ext(IteChip::It8705F));
    }

    #[test]
    fn tach_becomes_rpm() {
        assert_eq!(rpm_from_tach(0x3f), None);
        assert_eq!(rpm_from_tach(0xFFFF), Some(0.0));
        let rpm = rpm_from_tach(675).unwrap();
        assert!((rpm - 1000.0).abs() < 0.01);
    }

    #[test]
    fn control_reads_back_as_percent() {
        assert_eq!(control_percent(0x80, None), None);
        assert_eq!(control_percent(0x00, Some(255)), Some(100.0));
        assert_eq!(control_percent(0x7F, None), Some(100.0));
        assert_eq!(control_percent(0x00, Some(128)), Some(50.0));
    }
}
