//! A small reader for Windows programs (PE files): headers, sections and imports.

use super::facts::entropy;
use serde::Serialize;

/// Sections whose entropy is at least this look compressed or encrypted.
pub const HIGH_ENTROPY: f64 = 7.2;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub name: String,
    pub virtual_size: u32,
    pub raw_size: u32,
    /// None when the section lies past what Akmē read of the file.
    pub entropy: Option<f64>,
    pub executable: bool,
    pub writable: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PeInfo {
    /// "x64", "x86", "ARM64"...
    pub machine: String,
    pub bits: u8,
    /// Link time as Unix seconds. Reproducible builds put a hash here instead of a date.
    pub timestamp: u32,
    pub dll: bool,
    pub driver: bool,
    pub dotnet: bool,
    pub subsystem: String,
    pub sections: Vec<Section>,
    /// Libraries the program loads, in file order.
    pub import_dlls: Vec<String>,
    /// Functions it imports from them.
    pub import_functions: u32,
    /// A signature is stored inside the file (Authenticode).
    pub embedded_signature: bool,
    /// Why the file looks packed, if it does.
    pub packed: Option<String>,
}

fn u16_at(d: &[u8], o: usize) -> Option<u16> {
    d.get(o..o.checked_add(2)?).map(|b| u16::from_le_bytes([b[0], b[1]]))
}
fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    d.get(o..o.checked_add(4)?).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}
fn u64_at(d: &[u8], o: usize) -> Option<u64> {
    d.get(o..o.checked_add(8)?).map(|b| u64::from_le_bytes(b.try_into().unwrap_or([0; 8])))
}

pub fn machine_name(m: u16) -> String {
    match m {
        0x8664 => "x64".into(),
        0x014c => "x86".into(),
        0xaa64 => "ARM64".into(),
        0x01c4 => "ARM".into(),
        0x0200 => "Itanium".into(),
        0xa641 => "ARM64EC".into(),
        other => format!("machine 0x{other:04x}"),
    }
}

fn subsystem_name(s: u16) -> &'static str {
    match s {
        1 => "Native",
        2 => "Windows (window)",
        3 => "Console",
        9 => "Windows CE",
        10..=13 => "EFI",
        16 => "Boot application",
        _ => "Other",
    }
}

/// Packers known by their section names.
fn packer_of(name: &str) -> Option<&'static str> {
    let n = name.to_ascii_lowercase();
    let known: [(&str, &str); 12] = [
        ("upx", "UPX"),
        (".aspack", "ASPack"),
        (".adata", "ASPack"),
        (".mpress", "MPRESS"),
        (".petite", "Petite"),
        (".nsp", "NsPack"),
        (".themida", "Themida"),
        (".winlice", "WinLicense"),
        (".vmp", "VMProtect"),
        (".enigma", "Enigma Protector"),
        ("pec2", "PECompact"),
        ("kkrunchy", "kkrunchy"),
    ];
    known.iter().find(|(prefix, _)| n.starts_with(prefix)).map(|(_, p)| *p)
}

/// Why a program looks packed: a known packer's section, or code that is nearly random.
pub fn packed_hint(sections: &[Section]) -> Option<String> {
    if let Some(p) = sections.iter().find_map(|s| packer_of(&s.name)) {
        return Some(format!("Its sections carry the name of the {p} packer."));
    }
    let hot = sections.iter().find(|s| s.executable && s.raw_size >= 1024 && s.entropy.is_some_and(|e| e >= HIGH_ENTROPY));
    hot.map(|s| format!("The code section {} is close to random data: the program is probably packed or encrypted.", s.name))
}

struct RawSection {
    va: u32,
    vsize: u32,
    raw_ptr: u32,
    raw_size: u32,
}

/// The file offset of a relative virtual address.
fn offset_of(sections: &[RawSection], rva: u32) -> Option<usize> {
    sections.iter().find_map(|s| {
        let span = s.vsize.max(s.raw_size);
        (rva >= s.va && rva < s.va.saturating_add(span)).then(|| (rva - s.va) as usize + s.raw_ptr as usize)
    })
}

fn c_string(d: &[u8], o: usize, max: usize) -> Option<String> {
    let tail = d.get(o..)?;
    let end = tail.iter().take(max).position(|&b| b == 0)?;
    Some(String::from_utf8_lossy(&tail[..end]).into_owned())
}

/// Reads the headers, sections and imports of the PE file in `d` (the whole file or its start).
pub fn parse(d: &[u8]) -> Result<PeInfo, String> {
    let bad = || "This is not a valid Windows program.".to_string();
    if !d.starts_with(b"MZ") {
        return Err(bad());
    }
    let pe = u32_at(d, 0x3c).ok_or_else(bad)? as usize;
    if d.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err(bad());
    }
    let coff = pe + 4;
    let machine = u16_at(d, coff).ok_or_else(bad)?;
    let count = u16_at(d, coff + 2).ok_or_else(bad)? as usize;
    let timestamp = u32_at(d, coff + 4).ok_or_else(bad)?;
    let opt_size = u16_at(d, coff + 16).ok_or_else(bad)? as usize;
    let characteristics = u16_at(d, coff + 18).ok_or_else(bad)?;
    let opt = coff + 20;
    let magic = u16_at(d, opt).ok_or_else(bad)?;
    let (bits, dirs_at) = match magic {
        0x10b => (32u8, opt + 96),
        0x20b => (64u8, opt + 112),
        _ => return Err(bad()),
    };
    let subsystem = u16_at(d, opt + 68).unwrap_or(0);
    let dir_count = u32_at(d, dirs_at - 4).unwrap_or(0).min(16) as usize;
    let dir = |i: usize| -> (u32, u32) {
        if i >= dir_count {
            return (0, 0);
        }
        (u32_at(d, dirs_at + i * 8).unwrap_or(0), u32_at(d, dirs_at + i * 8 + 4).unwrap_or(0))
    };

    let table = opt + opt_size;
    let mut raw = Vec::new();
    let mut sections = Vec::new();
    for i in 0..count.min(96) {
        let s = table + i * 40;
        let Some(name_bytes) = d.get(s..s + 8) else { break };
        let name = String::from_utf8_lossy(name_bytes).trim_end_matches('\0').to_string();
        let vsize = u32_at(d, s + 8).unwrap_or(0);
        let va = u32_at(d, s + 12).unwrap_or(0);
        let raw_size = u32_at(d, s + 16).unwrap_or(0);
        let raw_ptr = u32_at(d, s + 20).unwrap_or(0);
        let flags = u32_at(d, s + 36).unwrap_or(0);
        let start = raw_ptr as usize;
        let end = start.saturating_add(raw_size as usize);
        let entropy = if raw_size == 0 { Some(0.0) } else { d.get(start..end).map(entropy) };
        raw.push(RawSection { va, vsize, raw_ptr, raw_size });
        sections.push(Section {
            name,
            virtual_size: vsize,
            raw_size,
            entropy,
            executable: flags & 0x2000_0000 != 0,
            writable: flags & 0x8000_0000 != 0,
        });
    }

    let (import_dlls, import_functions) = imports(d, &raw, dir(1).0, bits);
    let packed = packed_hint(&sections);
    Ok(PeInfo {
        machine: machine_name(machine),
        bits,
        timestamp,
        dll: characteristics & 0x2000 != 0,
        driver: subsystem == 1,
        dotnet: dir(14).0 != 0,
        subsystem: subsystem_name(subsystem).into(),
        sections,
        import_dlls,
        import_functions,
        embedded_signature: dir(4).1 != 0,
        packed,
    })
}

/// The imported libraries and how many functions come from them.
fn imports(d: &[u8], sections: &[RawSection], rva: u32, bits: u8) -> (Vec<String>, u32) {
    let mut dlls = Vec::new();
    let mut functions = 0u32;
    let Some(mut at) = (rva != 0).then(|| offset_of(sections, rva)).flatten() else { return (dlls, 0) };
    let step = if bits == 64 { 8 } else { 4 };
    for _ in 0..2048 {
        let (Some(lookup), Some(name), Some(first)) = (u32_at(d, at), u32_at(d, at + 12), u32_at(d, at + 16)) else { break };
        if lookup == 0 && name == 0 && first == 0 {
            break;
        }
        if let Some(n) = offset_of(sections, name).and_then(|o| c_string(d, o, 256)) {
            dlls.push(n);
        }
        let thunks = if lookup != 0 { lookup } else { first };
        if let Some(mut t) = offset_of(sections, thunks) {
            for _ in 0..65536 {
                let entry = if bits == 64 { u64_at(d, t) } else { u32_at(d, t).map(u64::from) };
                match entry {
                    Some(0) | None => break,
                    Some(_) => functions += 1,
                }
                t += step;
            }
        }
        at += 20;
    }
    (dlls, functions)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn put16(d: &mut [u8], o: usize, v: u16) {
        d[o..o + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn put32(d: &mut [u8], o: usize, v: u32) {
        d[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// A tiny 64-bit PE: one code section filled with `code`, one data section with two imports
    /// from KERNEL32.dll and one from USER32.dll.
    pub(crate) fn sample(code_name: &str, code: &[u8]) -> Vec<u8> {
        let mut d = vec![0u8; 0x600];
        d[0..2].copy_from_slice(b"MZ");
        put32(&mut d, 0x3c, 0x80);
        d[0x80..0x84].copy_from_slice(b"PE\0\0");
        let coff = 0x84;
        put16(&mut d, coff, 0x8664);
        put16(&mut d, coff + 2, 2);
        put32(&mut d, coff + 4, 1_700_000_000);
        put16(&mut d, coff + 16, 240);
        put16(&mut d, coff + 18, 0x0022);
        let opt = coff + 20;
        put16(&mut d, opt, 0x20b);
        put16(&mut d, opt + 68, 3);
        put32(&mut d, opt + 108, 16);
        // Import directory at RVA 0x2000.
        put32(&mut d, opt + 112 + 8, 0x2000);
        put32(&mut d, opt + 112 + 12, 60);
        let table = opt + 240;
        let mut section = |i: usize, name: &str, va: u32, raw_ptr: u32, size: u32, flags: u32| {
            let s = table + i * 40;
            d[s..s + name.len()].copy_from_slice(name.as_bytes());
            put32(&mut d, s + 8, size);
            put32(&mut d, s + 12, va);
            put32(&mut d, s + 16, size);
            put32(&mut d, s + 20, raw_ptr);
            put32(&mut d, s + 36, flags);
        };
        section(0, code_name, 0x1000, 0x200, 0x200, 0x6000_0020);
        section(1, ".idata", 0x2000, 0x400, 0x200, 0xc000_0040);
        d[0x200..0x200 + code.len().min(0x200)].copy_from_slice(&code[..code.len().min(0x200)]);
        // Two descriptors and the terminator at file 0x400 (RVA 0x2000).
        let desc = |d: &mut Vec<u8>, i: usize, thunks: u32, name: u32| {
            let o = 0x400 + i * 20;
            put32(d, o, thunks);
            put32(d, o + 12, name);
            put32(d, o + 16, thunks);
        };
        desc(&mut d, 0, 0x2080, 0x2100);
        desc(&mut d, 1, 0x20a0, 0x2110);
        // KERNEL32 thunks: two names then zero. USER32: one.
        let mut q = |o: usize, v: u64| d[o..o + 8].copy_from_slice(&v.to_le_bytes());
        q(0x480, 0x2120);
        q(0x488, 0x2130);
        q(0x490, 0);
        q(0x4a0, 0x2140);
        q(0x4a8, 0);
        d[0x500..0x50c].copy_from_slice(b"KERNEL32.dll");
        d[0x510..0x51a].copy_from_slice(b"USER32.dll");
        d
    }

    #[test]
    fn reads_headers_sections_and_imports() {
        let pe = parse(&sample(".text", &[0x90; 0x200])).unwrap();
        assert_eq!(pe.machine, "x64");
        assert_eq!(pe.bits, 64);
        assert_eq!(pe.timestamp, 1_700_000_000);
        assert!(!pe.dll && !pe.driver && !pe.dotnet && !pe.embedded_signature);
        assert_eq!(pe.subsystem, "Console");
        assert_eq!(pe.sections.len(), 2);
        assert_eq!(pe.sections[0].name, ".text");
        assert!(pe.sections[0].executable && !pe.sections[0].writable);
        assert_eq!(pe.sections[0].entropy, Some(0.0));
        assert_eq!(pe.import_dlls, vec!["KERNEL32.dll".to_string(), "USER32.dll".to_string()]);
        assert_eq!(pe.import_functions, 3);
        assert_eq!(pe.packed, None);
    }

    #[test]
    fn spots_packers() {
        let pe = parse(&sample("UPX1", &[0x90; 0x200])).unwrap();
        assert!(pe.packed.unwrap().contains("UPX"));
        // Code that looks random.
        let noise: Vec<u8> = (0..0x200u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        let pe = parse(&sample(".text", &noise)).unwrap();
        assert!(pe.sections[0].entropy.unwrap() >= HIGH_ENTROPY, "{:?}", pe.sections[0].entropy);
        // Too small to judge: a few hundred random bytes prove nothing.
        assert!(pe.packed.is_none());
        let mut big = pe.sections[0].clone();
        big.raw_size = 0x4000;
        assert!(packed_hint(&[big.clone()]).unwrap().contains(".text"));
        big.entropy = Some(6.1);
        assert!(packed_hint(&[big]).is_none());
    }

    #[test]
    fn refuses_garbage() {
        assert!(parse(b"MZ").is_err());
        assert!(parse(b"hello").is_err());
        let mut d = sample(".text", &[0; 4]);
        d[0x80] = b'X';
        assert!(parse(&d).is_err());
        // Cut short: headers only, no panic.
        let d = sample(".text", &[0; 4]);
        assert!(parse(&d[..0x1a0]).is_ok());
    }

    #[test]
    fn machines() {
        assert_eq!(machine_name(0x14c), "x86");
        assert_eq!(machine_name(0xaa64), "ARM64");
        assert_eq!(machine_name(0x1234), "machine 0x1234");
    }
}
