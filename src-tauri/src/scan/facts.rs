//! Hashes, entropy and file type, read straight from the file on disk.

use super::{pe, FileReport};
use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// PE details are read from the first bytes of the file only; programs bigger than this keep the
/// sections that start past it without an entropy.
const PE_READ_LIMIT: u64 = 128 << 20;

pub struct Digests {
    pub md5: String,
    pub sha1: String,
    pub sha256: String,
    pub size: u64,
    pub entropy: f64,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Shannon entropy in bits per byte from a byte histogram.
pub fn entropy_of(counts: &[u64; 256], total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    let n = total as f64;
    counts
        .iter()
        .filter(|&&c| c > 0)
        .map(|&c| {
            let p = c as f64 / n;
            -p * p.log2()
        })
        .sum()
}

/// Entropy of a slice.
pub fn entropy(data: &[u8]) -> f64 {
    let mut counts = [0u64; 256];
    for &b in data {
        counts[b as usize] += 1;
    }
    entropy_of(&counts, data.len() as u64)
}

/// MD5, SHA-1, SHA-256 and the entropy of everything `r` gives, in one pass.
pub fn digest<R: Read>(mut r: R) -> io::Result<Digests> {
    let (mut md5, mut sha1, mut sha256) = (Md5::new(), Sha1::new(), Sha256::new());
    let mut counts = [0u64; 256];
    let mut size = 0u64;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = match r.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let chunk = &buf[..n];
        md5.update(chunk);
        sha1.update(chunk);
        sha256.update(chunk);
        for &b in chunk {
            counts[b as usize] += 1;
        }
        size += n as u64;
    }
    Ok(Digests {
        md5: hex(&md5.finalize()),
        sha1: hex(&sha1.finalize()),
        sha256: hex(&sha256.finalize()),
        size,
        entropy: entropy_of(&counts, size),
    })
}

/// What the first bytes of a file say it is. `pe` refines "MZ" files.
pub fn kind(head: &[u8], pe: Option<&pe::PeInfo>) -> String {
    if let Some(p) = pe {
        let what = if p.driver {
            "Windows driver"
        } else if p.dll {
            "Windows library (DLL)"
        } else {
            "Windows program"
        };
        let net = if p.dotnet { ", .NET" } else { "" };
        return format!("{what}, {}{net}", p.machine);
    }
    let starts = |m: &[u8]| head.starts_with(m);
    let found = if starts(b"MZ") {
        "DOS or damaged Windows program"
    } else if starts(b"PK\x03\x04") || starts(b"PK\x05\x06") {
        "ZIP archive (also Office documents, JAR and APK)"
    } else if starts(b"Rar!\x1a\x07") {
        "RAR archive"
    } else if starts(b"7z\xbc\xaf\x27\x1c") {
        "7-Zip archive"
    } else if starts(b"\x1f\x8b") {
        "Gzip archive"
    } else if starts(b"MSCF") {
        "Cabinet archive"
    } else if starts(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1") {
        "Windows Installer or old Office document"
    } else if starts(b"%PDF") {
        "PDF document"
    } else if starts(b"\x7fELF") {
        "Linux program (ELF)"
    } else if starts(b"\xcf\xfa\xed\xfe") || starts(b"\xce\xfa\xed\xfe") || starts(b"\xca\xfe\xba\xbe") {
        "macOS program (Mach-O)"
    } else if starts(b"\x89PNG") {
        "PNG image"
    } else if starts(b"\xff\xd8\xff") {
        "JPEG image"
    } else if starts(b"GIF8") {
        "GIF image"
    } else if starts(b"L\x00\x00\x00\x01\x14\x02\x00") {
        "Windows shortcut"
    } else if starts(b"#!") {
        "Script"
    } else if starts(b"{\\rtf") {
        "RTF document"
    } else if starts(b"\xef\xbb\xbf") || starts(b"\xff\xfe") || (!head.is_empty() && looks_like_text(head)) {
        "Text"
    } else {
        "Unknown type"
    };
    found.to_string()
}

fn looks_like_text(head: &[u8]) -> bool {
    head.iter().all(|&b| b == b'\n' || b == b'\r' || b == b'\t' || (0x20..0x7f).contains(&b) || b >= 0x80)
}

/// Step 1 without Windows: hashes, type and PE details. The signature is added by `plat::scan`.
pub fn analyze(path: &Path) -> Result<FileReport, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Akmē cannot open this file: {e}"))?;
    if !meta.is_file() {
        return Err("This is a folder, not a file. Pick one file.".into());
    }
    let open = || File::open(path).map_err(|e| format!("Akmē cannot read this file: {e}"));
    let digests = digest(open()?).map_err(|e| format!("Akmē could not read the whole file: {e}"))?;
    let mut head = Vec::new();
    open()?.take(PE_READ_LIMIT).read_to_end(&mut head).map_err(|e| format!("Akmē cannot read this file: {e}"))?;
    let pe = if head.starts_with(b"MZ") { pe::parse(&head).ok() } else { None };
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(FileReport {
        path: path.display().to_string(),
        name,
        size: digests.size,
        kind: kind(&head[..head.len().min(64)], pe.as_ref()),
        md5: digests.md5,
        sha1: digests.sha1,
        sha256: digests.sha256,
        entropy: digests.entropy,
        pe,
        signature: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_digests() {
        let d = digest(&b"abc"[..]).unwrap();
        assert_eq!(d.md5, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(d.sha1, "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(d.sha256, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(d.size, 3);
    }

    #[test]
    fn empty_file() {
        let d = digest(&b""[..]).unwrap();
        assert_eq!(d.sha256, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(d.entropy, 0.0);
    }

    #[test]
    fn entropy_bounds() {
        assert_eq!(entropy(&[7u8; 1000]), 0.0);
        let all: Vec<u8> = (0..=255u8).collect();
        assert!((entropy(&all) - 8.0).abs() < 1e-9);
        assert!((entropy(b"abab") - 1.0).abs() < 1e-9);
    }

    #[test]
    fn magic_bytes() {
        assert!(kind(b"PK\x03\x04rest", None).starts_with("ZIP"));
        assert_eq!(kind(b"%PDF-1.7", None), "PDF document");
        assert_eq!(kind(b"\x7fELF\x02", None), "Linux program (ELF)");
        assert_eq!(kind(b"hello world\r\n", None), "Text");
        assert_eq!(kind(b"\x00\x01\x02\x03", None), "Unknown type");
        assert_eq!(kind(b"MZ\x90\x00", None), "DOS or damaged Windows program");
    }
}
