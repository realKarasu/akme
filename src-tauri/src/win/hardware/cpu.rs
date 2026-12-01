//! The processor as CPUID and Windows describe it: name, family, instruction sets, cores,
//! threads and caches. Nothing here needs administrator.

use super::{CacheInfo, CpuInfo};
use std::arch::x86_64::{__cpuid, __cpuid_count};
use windows::Win32::System::SystemInformation::{GetLogicalProcessorInformationEx, RelationAll, GROUP_AFFINITY};

/// Family, model and stepping as CPU-Z shows them (extended fields folded in).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Signature {
    pub family: u32,
    pub model: u32,
    pub stepping: u32,
}

/// Decodes CPUID leaf 1 EAX.
pub fn signature(eax: u32) -> Signature {
    let stepping = eax & 0xF;
    let base_model = (eax >> 4) & 0xF;
    let base_family = (eax >> 8) & 0xF;
    let ext_model = (eax >> 16) & 0xF;
    let ext_family = (eax >> 20) & 0xFF;
    let family = if base_family == 0xF { base_family + ext_family } else { base_family };
    let model = if base_family == 0x6 || base_family == 0xF { (ext_model << 4) | base_model } else { base_model };
    Signature { family, model, stepping }
}

/// The feature registers the instruction list is read from.
#[derive(Clone, Copy, Debug, Default)]
pub struct Features {
    pub ecx1: u32,
    pub edx1: u32,
    pub ebx7: u32,
    pub ecx7: u32,
    pub ecx81: u32,
    pub edx81: u32,
}

fn bit(reg: u32, n: u32) -> bool {
    reg & (1 << n) != 0
}

/// The instruction sets CPU-Z lists, in its order.
pub fn instructions(f: &Features) -> Vec<&'static str> {
    let list = [
        ("MMX", bit(f.edx1, 23)),
        ("SSE", bit(f.edx1, 25)),
        ("SSE2", bit(f.edx1, 26)),
        ("SSE3", bit(f.ecx1, 0)),
        ("SSSE3", bit(f.ecx1, 9)),
        ("SSE4.1", bit(f.ecx1, 19)),
        ("SSE4.2", bit(f.ecx1, 20)),
        ("SSE4A", bit(f.ecx81, 6)),
        ("x86-64", bit(f.edx81, 29)),
        ("AES", bit(f.ecx1, 25)),
        ("AVX", bit(f.ecx1, 28)),
        ("AVX2", bit(f.ebx7, 5)),
        ("AVX-512F", bit(f.ebx7, 16)),
        ("AVX-512 VNNI", bit(f.ecx7, 11)),
        ("FMA3", bit(f.ecx1, 12)),
        ("FMA4", bit(f.ecx81, 16)),
        ("F16C", bit(f.ecx1, 29)),
        ("BMI1", bit(f.ebx7, 3)),
        ("BMI2", bit(f.ebx7, 8)),
        ("SHA", bit(f.ebx7, 29)),
        ("POPCNT", bit(f.ecx1, 23)),
        ("RDRAND", bit(f.ecx1, 30)),
        ("VT-x", bit(f.ecx1, 5)),
        ("AMD-V", bit(f.ecx81, 2)),
    ];
    list.iter().filter(|(_, on)| *on).map(|(name, _)| *name).collect()
}

/// The family name of the chip, when Akmē knows it.
pub fn codename(vendor: &str, s: Signature) -> Option<&'static str> {
    let name = match vendor {
        "AuthenticAMD" => match (s.family, s.model) {
            (0x17, 0x01) => "Summit Ridge (Zen)",
            (0x17, 0x08) => "Pinnacle Ridge (Zen+)",
            (0x17, 0x11) => "Raven Ridge (Zen)",
            (0x17, 0x18) => "Picasso (Zen+)",
            (0x17, 0x31) => "Castle Peak (Zen 2)",
            (0x17, 0x60) => "Renoir (Zen 2)",
            (0x17, 0x68) => "Lucienne (Zen 2)",
            (0x17, 0x71) => "Matisse (Zen 2)",
            (0x17, 0x90) => "Van Gogh (Zen 2)",
            (0x17, 0xA0) => "Mendocino (Zen 2)",
            (0x19, 0x01) => "Milan (Zen 3)",
            (0x19, 0x08) => "Chagall (Zen 3)",
            (0x19, 0x21) => "Vermeer (Zen 3)",
            (0x19, 0x40 | 0x44) => "Rembrandt (Zen 3+)",
            (0x19, 0x50) => "Cezanne (Zen 3)",
            (0x19, 0x11) => "Genoa (Zen 4)",
            (0x19, 0x18) => "Storm Peak (Zen 4)",
            (0x19, 0x61) => "Raphael (Zen 4)",
            (0x19, 0x74 | 0x75) => "Phoenix (Zen 4)",
            (0x19, 0x78) => "Phoenix 2 (Zen 4)",
            (0x1A, 0x02 | 0x11) => "Turin (Zen 5)",
            (0x1A, 0x24) => "Strix Point (Zen 5)",
            (0x1A, 0x44) => "Granite Ridge (Zen 5)",
            (0x1A, 0x60) => "Krackan Point (Zen 5)",
            (0x1A, 0x70) => "Strix Halo (Zen 5)",
            _ => return None,
        },
        "GenuineIntel" if s.family == 6 => match s.model {
            0x4E | 0x5E => "Skylake",
            0x55 => "Skylake-X / Cascade Lake",
            0x8E => "Kaby Lake",
            0x9E => "Coffee Lake",
            0xA5 | 0xA6 => "Comet Lake",
            0xA7 => "Rocket Lake",
            0x7D | 0x7E => "Ice Lake",
            0x6A | 0x6C => "Ice Lake-SP",
            0x8C | 0x8D => "Tiger Lake",
            0x97 | 0x9A => "Alder Lake",
            0xB7 | 0xBA | 0xBF => "Raptor Lake",
            0xAA | 0xAC => "Meteor Lake",
            0xBD => "Lunar Lake",
            0xC5 | 0xC6 => "Arrow Lake",
            0x8F => "Sapphire Rapids",
            0xCF => "Emerald Rapids",
            _ => return None,
        },
        _ => return None,
    };
    Some(name)
}

fn regs_text(regs: &[u32]) -> String {
    let bytes: Vec<u8> = regs.iter().flat_map(|r| r.to_le_bytes()).collect();
    let len = bytes.iter().position(|&c| c == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..len]).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Vendor string, brand name, signature and features, from CPUID.
pub fn cpuid() -> (String, String, Signature, Features) {
    // CPUID exists on every x86-64 processor; leaves past the maximum are not read.
    let l0 = __cpuid(0);
    let vendor = regs_text(&[l0.ebx, l0.edx, l0.ecx]);
    let l1 = __cpuid(1);
    let mut f = Features { ecx1: l1.ecx, edx1: l1.edx, ..Default::default() };
    if l0.eax >= 7 {
        let l7 = __cpuid_count(7, 0);
        f.ebx7 = l7.ebx;
        f.ecx7 = l7.ecx;
    }
    let max_ext = __cpuid(0x8000_0000).eax;
    if max_ext >= 0x8000_0001 {
        let e = __cpuid(0x8000_0001);
        f.ecx81 = e.ecx;
        f.edx81 = e.edx;
    }
    let brand = if max_ext >= 0x8000_0004 {
        let r: Vec<u32> = (0x8000_0002..=0x8000_0004u32)
            .flat_map(|leaf| {
                let c = __cpuid(leaf);
                [c.eax, c.ebx, c.ecx, c.edx]
            })
            .collect();
        regs_text(&r)
    } else {
        String::new()
    };
    (vendor, brand, signature(l1.eax), f)
}

/// One physical core: its group, the logical processors it runs, and its efficiency class.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Core {
    pub group: u16,
    pub mask: u64,
    pub class: u8,
}

impl Core {
    /// Affinity for the first logical processor of this core.
    pub fn first_thread(&self) -> GROUP_AFFINITY {
        let low = self.mask & self.mask.wrapping_neg();
        GROUP_AFFINITY { Mask: low as usize, Group: self.group, Reserved: [0; 3] }
    }
}

/// Cores and caches decoded from a `GetLogicalProcessorInformationEx(RelationAll)` buffer.
#[derive(Debug, Default, PartialEq)]
pub struct Topology {
    pub cores: Vec<Core>,
    pub packages: u32,
    pub caches: Vec<CacheInfo>,
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    b.get(i..i + 2).map_or(0, |s| u16::from_le_bytes([s[0], s[1]]))
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    b.get(i..i + 4).map_or(0, |s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn u64_at(b: &[u8], i: usize) -> u64 {
    b.get(i..i + 8).map_or(0, |s| u64::from_le_bytes(s.try_into().unwrap_or([0; 8])))
}

/// Parses the records: core (0), cache (2) and package (3). Others are skipped.
pub fn parse_topology(buf: &[u8]) -> Topology {
    let mut t = Topology::default();
    let mut at = 0usize;
    while at + 8 <= buf.len() {
        let kind = u32_at(buf, at);
        let size = u32_at(buf, at + 4) as usize;
        if size < 8 || at + size > buf.len() {
            break;
        }
        let r = &buf[at..at + size];
        match kind {
            0 => {
                let class = r.get(9).copied().unwrap_or(0);
                let groups = u16_at(r, 30) as usize;
                for g in 0..groups.max(1) {
                    let base = 32 + g * 16;
                    let mask = u64_at(r, base);
                    if mask != 0 {
                        t.cores.push(Core { group: u16_at(r, base + 8), mask, class });
                    }
                }
            }
            2 => {
                let level = r.get(8).copied().unwrap_or(0);
                let ways = r.get(9).copied().unwrap_or(0);
                let line = u16_at(r, 10);
                let bytes = u32_at(r, 12);
                let kind = match u32_at(r, 16) {
                    1 => "instruction",
                    2 => "data",
                    3 => "trace",
                    _ => "unified",
                };
                let size_kb = bytes / 1024;
                match t.caches.iter_mut().find(|c| c.level == level && c.kind == kind && c.size_kb == size_kb) {
                    Some(c) => c.count += 1,
                    None => t.caches.push(CacheInfo { level, kind: kind.into(), size_kb, count: 1, ways, line_size: line }),
                }
            }
            3 => t.packages += 1,
            _ => {}
        }
        at += size;
    }
    t.caches.sort_by_key(|c| (c.level, c.kind != "data"));
    t
}

/// Reads the topology from Windows. Empty when the call fails.
pub fn topology() -> Topology {
    unsafe {
        let mut len = 0u32;
        let _ = GetLogicalProcessorInformationEx(RelationAll, None, &mut len);
        if len == 0 {
            return Topology::default();
        }
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        if GetLogicalProcessorInformationEx(RelationAll, Some(buf.as_mut_ptr().cast()), &mut len).is_err() {
            return Topology::default();
        }
        let bytes = std::slice::from_raw_parts(buf.as_ptr() as *const u8, len as usize);
        parse_topology(bytes)
    }
}

/// "8 performance + 16 efficient" when the cores differ, else the plain count.
pub fn core_split(cores: &[Core]) -> Option<String> {
    let top = cores.iter().map(|c| c.class).max()?;
    let fast = cores.iter().filter(|c| c.class == top).count();
    let slow = cores.len() - fast;
    (slow > 0).then(|| format!("{fast} performance + {slow} efficient"))
}

/// Base clock Windows recorded at start, in MHz.
pub fn nominal_mhz() -> Option<u32> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    let key = winreg::RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0").ok()?;
    key.get_value::<u32, _>("~MHz").ok().filter(|&m| m > 0)
}

/// Everything CPUID and Windows say. The socket and clocks from SMBIOS are added by the caller.
pub fn info() -> CpuInfo {
    let (vendor, brand, sig, f) = cpuid();
    let topo = topology();
    let threads: u32 = topo.cores.iter().map(|c| c.mask.count_ones()).sum();
    CpuInfo {
        name: if brand.is_empty() { vendor.clone() } else { brand },
        vendor: match vendor.as_str() {
            "AuthenticAMD" => "AMD".into(),
            "GenuineIntel" => "Intel".into(),
            v => v.to_string(),
        },
        family: sig.family,
        model: sig.model,
        stepping: sig.stepping,
        codename: codename(&vendor, sig).map(String::from),
        packages: topo.packages.max(1),
        cores: topo.cores.len() as u32,
        threads,
        core_split: core_split(&topo.cores),
        base_mhz: nominal_mhz(),
        max_mhz: None,
        bus_mhz: None,
        socket: None,
        caches: topo.caches,
        instructions: instructions(&f).into_iter().map(String::from).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_fold_the_extended_fields() {
        // Ryzen 7 9800X3D: family 1Ah, model 44h, stepping 0.
        assert_eq!(signature(0x00B4_0F40), Signature { family: 0x1A, model: 0x44, stepping: 0 });
        // Ryzen 9 5900X: family 19h, model 21h, stepping 0.
        assert_eq!(signature(0x00A2_0F10), Signature { family: 0x19, model: 0x21, stepping: 0 });
        // Core i9-13900K: family 6, model B7h, stepping 1.
        assert_eq!(signature(0x000B_0671), Signature { family: 6, model: 0xB7, stepping: 1 });
        // An old family 5 chip keeps its plain model.
        assert_eq!(signature(0x0000_0543), Signature { family: 5, model: 4, stepping: 3 });
    }

    #[test]
    fn instruction_sets_follow_their_bits() {
        let f = Features {
            ecx1: (1 << 0) | (1 << 20) | (1 << 28),
            edx1: 1 << 26,
            ebx7: (1 << 5) | (1 << 16),
            ecx81: 1 << 2,
            edx81: 1 << 29,
            ..Default::default()
        };
        assert_eq!(instructions(&f), vec!["SSE2", "SSE3", "SSE4.2", "x86-64", "AVX", "AVX2", "AVX-512F", "AMD-V"]);
        assert!(instructions(&Features::default()).is_empty());
    }

    #[test]
    fn codenames_need_vendor_and_model() {
        let s = |family, model| Signature { family, model, stepping: 0 };
        assert_eq!(codename("AuthenticAMD", s(0x1A, 0x44)), Some("Granite Ridge (Zen 5)"));
        assert_eq!(codename("AuthenticAMD", s(0x19, 0x61)), Some("Raphael (Zen 4)"));
        assert_eq!(codename("GenuineIntel", s(6, 0xB7)), Some("Raptor Lake"));
        assert_eq!(codename("GenuineIntel", s(0x13, 0x01)), None);
        assert_eq!(codename("HygonGenuine", s(0x18, 0x01)), None);
    }

    fn record(kind: u32, body: &[u8]) -> Vec<u8> {
        let mut r = kind.to_le_bytes().to_vec();
        r.extend_from_slice(&((body.len() + 8) as u32).to_le_bytes());
        r.extend_from_slice(body);
        r
    }

    fn core(class: u8, mask: u64) -> Vec<u8> {
        let mut b = vec![0u8; 40];
        b[0] = 1;
        b[1] = class;
        b[22..24].copy_from_slice(&1u16.to_le_bytes());
        b[24..32].copy_from_slice(&mask.to_le_bytes());
        record(0, &b)
    }

    fn cache(level: u8, kind: u32, kb: u32) -> Vec<u8> {
        let mut b = vec![0u8; 48];
        b[0] = level;
        b[1] = 8;
        b[2..4].copy_from_slice(&64u16.to_le_bytes());
        b[4..8].copy_from_slice(&(kb * 1024).to_le_bytes());
        b[8..12].copy_from_slice(&kind.to_le_bytes());
        record(2, &b)
    }

    #[test]
    fn topology_counts_cores_threads_and_caches() {
        let mut buf = Vec::new();
        buf.extend(core(1, 0b11));
        buf.extend(core(1, 0b1100));
        buf.extend(core(0, 0b1_0000));
        buf.extend(cache(1, 2, 48));
        buf.extend(cache(1, 2, 48));
        buf.extend(cache(1, 1, 32));
        buf.extend(cache(3, 0, 32768));
        buf.extend(record(3, &[0u8; 40]));
        let t = parse_topology(&buf);
        assert_eq!(t.cores.len(), 3);
        assert_eq!(t.cores.iter().map(|c| c.mask.count_ones()).sum::<u32>(), 5);
        assert_eq!(t.packages, 1);
        assert_eq!(t.caches.len(), 3);
        assert_eq!((t.caches[0].level, t.caches[0].kind.as_str(), t.caches[0].count), (1, "data", 2));
        assert_eq!((t.caches[1].kind.as_str(), t.caches[1].size_kb), ("instruction", 32));
        assert_eq!(t.caches[2].size_kb, 32768);
        assert_eq!(core_split(&t.cores).as_deref(), Some("2 performance + 1 efficient"));
        assert_eq!(t.cores[1].first_thread().Mask, 0b100);
        // A truncated buffer stops cleanly.
        assert_eq!(parse_topology(&buf[..5]), Topology::default());
    }

    #[test]
    fn same_class_cores_have_no_split() {
        let c = Core { group: 0, mask: 1, class: 0 };
        assert_eq!(core_split(&[c, c]), None);
        assert_eq!(core_split(&[]), None);
    }
}
