//! The firmware tables (SMBIOS) Windows hands out without administrator: BIOS, board,
//! processor socket and the memory modules.

use super::{BoardInfo, MemoryModule};
use windows::Win32::System::SystemInformation::{GetSystemFirmwareTable, RSMB};

/// One SMBIOS structure: its type, formatted area and strings.
#[derive(Debug)]
pub struct Structure<'a> {
    pub kind: u8,
    pub data: &'a [u8],
    pub strings: Vec<String>,
}

impl Structure<'_> {
    pub fn byte(&self, at: usize) -> Option<u8> {
        self.data.get(at).copied()
    }

    pub fn word(&self, at: usize) -> Option<u16> {
        self.data.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn dword(&self, at: usize) -> Option<u32> {
        self.data.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// The string a byte at `at` points to (1-based), trimmed. None for empty or placeholder text.
    pub fn text(&self, at: usize) -> Option<String> {
        let i = self.byte(at)? as usize;
        let s = self.strings.get(i.checked_sub(1)?)?.trim();
        let junk =
            ["", "Default string", "To Be Filled By O.E.M.", "To be filled by O.E.M.", "System Product Name", "Not Specified", "Unknown"];
        (!junk.contains(&s)).then(|| s.to_string())
    }
}

/// Splits the table (after the 8-byte header Windows adds) into structures.
pub fn parse(raw: &[u8]) -> Vec<Structure<'_>> {
    let table = raw.get(8..).unwrap_or(&[]);
    let mut out = Vec::new();
    let mut at = 0usize;
    while at + 4 <= table.len() {
        let kind = table[at];
        let len = table[at + 1] as usize;
        if len < 4 || at + len > table.len() {
            break;
        }
        let data = &table[at..at + len];
        // Strings follow the formatted area and end with two zero bytes.
        let mut strings = Vec::new();
        let mut p = at + len;
        loop {
            let end = table[p..].iter().position(|&c| c == 0).map(|e| p + e);
            let Some(end) = end else { return out_with(out, kind, data, strings) };
            if end == p {
                p += 1;
                break;
            }
            strings.push(String::from_utf8_lossy(&table[p..end]).into_owned());
            p = end + 1;
        }
        if strings.is_empty() && table.get(p) == Some(&0) {
            p += 1;
        }
        out.push(Structure { kind, data, strings });
        if kind == 127 {
            break;
        }
        at = p;
    }
    out
}

fn out_with<'a>(mut out: Vec<Structure<'a>>, kind: u8, data: &'a [u8], strings: Vec<String>) -> Vec<Structure<'a>> {
    out.push(Structure { kind, data, strings });
    out
}

/// The raw table from Windows. Empty when it does not give one.
pub fn read() -> Vec<u8> {
    unsafe {
        let len = GetSystemFirmwareTable(RSMB, 0, None);
        if len == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u8; len as usize];
        let got = GetSystemFirmwareTable(RSMB, 0, Some(&mut buf));
        buf.truncate(got.min(len) as usize);
        buf
    }
}

/// SMBIOS dates are mm/dd/yyyy: shown as yyyy-mm-dd.
pub fn iso_date(s: &str) -> String {
    let p: Vec<&str> = s.trim().split(['/', '-']).collect();
    match p.as_slice() {
        [m, d, y] if m.len() <= 2 && d.len() <= 2 && y.len() == 4 => format!("{y}-{m:0>2}-{d:0>2}"),
        [m, d, y] if m.len() <= 2 && d.len() <= 2 && y.len() == 2 => format!("20{y}-{m:0>2}-{d:0>2}"),
        _ => s.trim().to_string(),
    }
}

pub fn board(list: &[Structure]) -> BoardInfo {
    let of = |k: u8| list.iter().find(|s| s.kind == k);
    let bios = of(0);
    let system = of(1);
    let base = of(2);
    BoardInfo {
        maker: base.and_then(|s| s.text(4)),
        model: base.and_then(|s| s.text(5)),
        revision: base.and_then(|s| s.text(6)),
        system_maker: system.and_then(|s| s.text(4)),
        system_model: system.and_then(|s| s.text(5)),
        bios_vendor: bios.and_then(|s| s.text(4)),
        bios_version: bios.and_then(|s| s.text(5)),
        bios_date: bios.and_then(|s| s.text(8)).map(|d| iso_date(&d)),
    }
}

/// Socket, bus clock and highest clock of the first processor.
pub fn processor(list: &[Structure]) -> (Option<String>, Option<u32>, Option<u32>) {
    let Some(p) = list.iter().find(|s| s.kind == 4) else { return (None, None, None) };
    let mhz = |at| p.word(at).filter(|&v| v > 0 && v < 0xFFFF).map(u32::from);
    (p.text(4), mhz(0x12), mhz(0x14))
}

pub fn memory_type(code: u8) -> Option<&'static str> {
    Some(match code {
        0x12 => "DDR",
        0x13 => "DDR2",
        0x18 => "DDR3",
        0x1A => "DDR4",
        0x1B => "LPDDR",
        0x1C => "LPDDR2",
        0x1D => "LPDDR3",
        0x1E => "LPDDR4",
        0x22 => "DDR5",
        0x23 => "LPDDR5",
        _ => return None,
    })
}

/// Memory makers stored as JEDEC codes on some modules (bank and id, as hex).
pub fn maker_name(raw: &str) -> String {
    let code = raw.trim().to_ascii_uppercase();
    let name = match code.get(..4).unwrap_or("") {
        "80CE" => "Samsung",
        "80AD" => "SK hynix",
        "802C" => "Micron",
        "04CD" => "G.Skill",
        "0198" => "Kingston",
        "029E" => "Corsair",
        "859B" => "Crucial",
        _ => return raw.trim().to_string(),
    };
    if code.chars().all(|c| c.is_ascii_hexdigit()) {
        name.into()
    } else {
        raw.trim().to_string()
    }
}

/// Size in MB of a type 17 structure, None for an empty slot.
fn module_mb(s: &Structure) -> Option<u64> {
    match s.word(0x0C)? {
        0 | 0xFFFF => None,
        0x7FFF => s.dword(0x1C).map(|v| u64::from(v & 0x7FFF_FFFF)).filter(|&v| v > 0),
        v if v & 0x8000 != 0 => Some(u64::from(v & 0x7FFF) / 1024).filter(|&v| v > 0),
        v => Some(u64::from(v)),
    }
}

fn speed(s: &Structure, at: usize, ext: usize) -> Option<u32> {
    match s.word(at)? {
        0 => None,
        0xFFFF => s.dword(ext).filter(|&v| v > 0),
        v => Some(u32::from(v)),
    }
}

/// Installed modules, and the number of slots on the board.
pub fn memory(list: &[Structure]) -> (Vec<MemoryModule>, Option<u32>) {
    let slots = list.iter().filter(|s| s.kind == 16).filter_map(|s| s.word(0x0D)).map(u32::from).sum::<u32>();
    let modules = list
        .iter()
        .filter(|s| s.kind == 17)
        .filter_map(|s| {
            let size_mb = module_mb(s)?;
            Some(MemoryModule {
                slot: s.text(0x10),
                bank: s.text(0x11),
                size_mb,
                kind: s.byte(0x12).and_then(memory_type).map(String::from),
                speed_mts: speed(s, 0x15, 0x54),
                configured_mts: speed(s, 0x20, 0x58),
                maker: s.text(0x17).map(|m| maker_name(&m)),
                part_number: s.text(0x1A),
            })
        })
        .collect();
    (modules, (slots > 0).then_some(slots))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn structure(kind: u8, formatted: &[u8], strings: &[&str]) -> Vec<u8> {
        let mut v = vec![kind, (formatted.len() + 4) as u8, 0, 0];
        v.extend_from_slice(formatted);
        for s in strings {
            v.extend_from_slice(s.as_bytes());
            v.push(0);
        }
        if strings.is_empty() {
            v.push(0);
        }
        v.push(0);
        v
    }

    fn table() -> Vec<u8> {
        let mut t = vec![0, 3, 6, 0, 0, 0, 0, 0];
        // BIOS: vendor 1, version 2, date 3 at offset 8.
        let mut bios = vec![0u8; 0x14];
        bios[0] = 1;
        bios[1] = 2;
        bios[4] = 3;
        t.extend(structure(0, &bios, &["American Megatrends International, LLC.", "3402", "11/08/2026"]));
        // Board: maker 1, product 2, version 3.
        t.extend(structure(2, &[1, 2, 3, 0], &["ASUSTeK COMPUTER INC.", "ROG STRIX X870E-E GAMING WIFI", "Rev 1.xx"]));
        // Processor: socket 1, bus 100 MHz, max 5200 MHz.
        let mut cpu = vec![0u8; 0x2C];
        cpu[0] = 1;
        cpu[0x0E..0x10].copy_from_slice(&100u16.to_le_bytes());
        cpu[0x10..0x12].copy_from_slice(&5200u16.to_le_bytes());
        t.extend(structure(4, &cpu, &["AM5"]));
        // Two slots in use out of four.
        let mut array = vec![0u8; 0x0B];
        array[0x09..0x0B].copy_from_slice(&4u16.to_le_bytes());
        t.extend(structure(16, &array, &[]));
        for (slot, size) in [("DIMM_A2", 16384u16), ("DIMM_B2", 16384)] {
            let mut m = vec![0u8; 0x5C - 4];
            m[0x08..0x0A].copy_from_slice(&size.to_le_bytes());
            m[0x0C] = 1;
            m[0x0D] = 2;
            m[0x0E] = 0x22;
            m[0x11..0x13].copy_from_slice(&6000u16.to_le_bytes());
            m[0x13] = 3;
            m[0x16] = 4;
            m[0x1C..0x1E].copy_from_slice(&6000u16.to_le_bytes());
            t.extend(structure(17, &m, &[slot, "BANK 0", "04CD000004CD", "F5-6000J3038F16G"]));
        }
        // An empty slot.
        t.extend(structure(17, &[0u8; 0x5C - 4], &[]));
        t.extend(structure(127, &[], &[]));
        t
    }

    #[test]
    fn reads_board_bios_and_socket() {
        let raw = table();
        let list = parse(&raw);
        assert_eq!(list.len(), 8);
        let b = board(&list);
        assert_eq!(b.maker.as_deref(), Some("ASUSTeK COMPUTER INC."));
        assert_eq!(b.model.as_deref(), Some("ROG STRIX X870E-E GAMING WIFI"));
        assert_eq!(b.bios_version.as_deref(), Some("3402"));
        assert_eq!(b.bios_date.as_deref(), Some("2026-11-08"));
        assert_eq!(b.system_maker, None);
        assert_eq!(processor(&list), (Some("AM5".into()), Some(100), Some(5200)));
    }

    #[test]
    fn reads_memory_modules() {
        let raw = table();
        let (modules, slots) = memory(&parse(&raw));
        assert_eq!(slots, Some(4));
        assert_eq!(modules.len(), 2);
        let m = &modules[0];
        assert_eq!(m.slot.as_deref(), Some("DIMM_A2"));
        assert_eq!(m.size_mb, 16384);
        assert_eq!(m.kind.as_deref(), Some("DDR5"));
        assert_eq!(m.speed_mts, Some(6000));
        assert_eq!(m.configured_mts, Some(6000));
        assert_eq!(m.maker.as_deref(), Some("G.Skill"));
        assert_eq!(m.part_number.as_deref(), Some("F5-6000J3038F16G"));
    }

    #[test]
    fn broken_tables_stop_cleanly() {
        assert!(parse(&[]).is_empty());
        let mut raw = table();
        raw.truncate(40);
        assert!(parse(&raw).len() <= 1);
    }

    #[test]
    fn dates_makers_and_types() {
        assert_eq!(iso_date("11/08/2026"), "2026-11-08");
        assert_eq!(iso_date("1/8/26"), "2026-01-08");
        assert_eq!(iso_date("someday"), "someday");
        assert_eq!(maker_name("80CE000080CE"), "Samsung");
        assert_eq!(maker_name("Kingston"), "Kingston");
        assert_eq!(maker_name("80CE Corp"), "80CE Corp");
        assert_eq!(memory_type(0x1A), Some("DDR4"));
        assert_eq!(memory_type(0x02), None);
    }
}
