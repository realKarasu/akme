//! The Disk space page on macOS. The start disk is scanned through its data volume, where
//! everything the person and their apps write lives; the read-only system volume next to it is
//! the same on every Mac and holds nothing that can be removed.
//!
//! A folder that belongs to another volume (a mounted disk, a disk image, the system volume seen
//! from the data one) is shown but not opened, so nothing is counted twice.

use crate::diskmap::{Drive, Entry};
use objc2_foundation::{NSFileManager, NSString, NSURL};
use std::ffi::{CStr, CString};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const DATA: &str = "/System/Volumes/Data";

pub fn list_dir(path: &Path) -> io::Result<Vec<Entry>> {
    let here = std::fs::metadata(path)?.dev();
    let mut out = Vec::new();
    for item in std::fs::read_dir(path)? {
        let Ok(item) = item else { continue };
        // Does not follow symbolic links.
        let Ok(meta) = item.metadata() else { continue };
        let symlink = meta.file_type().is_symlink();
        let dir = meta.is_dir() || (symlink && item.path().is_dir());
        out.push(Entry {
            name: item.file_name().to_string_lossy().into_owned(),
            dir,
            // Blocks on disk: a sparse disk image shows what it really takes, not what it could hold.
            size: if dir || symlink { 0 } else { meta.blocks() * 512 },
            link: symlink || (meta.is_dir() && meta.dev() != here),
        });
    }
    Ok(out)
}

struct Fs {
    fs: String,
    total: u64,
    free: u64,
    local: bool,
}

fn statfs(path: &Path) -> Option<Fs> {
    let c = CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let block = s.f_bsize as u64;
    let fs = unsafe { CStr::from_ptr(s.f_fstypename.as_ptr()) }.to_string_lossy().into_owned();
    Some(Fs { fs, total: s.f_blocks * block, free: s.f_bavail * block, local: (s.f_flags & libc::MNT_LOCAL as u32) != 0 })
}

/// The start disk's name in Finder: the entry of /Volumes that points at "/".
fn boot_name() -> String {
    std::fs::read_dir("/Volumes")
        .into_iter()
        .flatten()
        .flatten()
        .find(|e| e.file_type().is_ok_and(|t| t.is_symlink()) && std::fs::read_link(e.path()).is_ok_and(|t| t == Path::new("/")))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .unwrap_or_else(|| "Macintosh HD".into())
}

pub fn drives() -> Vec<Drive> {
    let mut out = Vec::new();
    let boot = if Path::new(DATA).is_dir() { PathBuf::from(DATA) } else { PathBuf::from("/") };
    if let Some(f) = statfs(&boot) {
        out.push(Drive {
            path: boot.display().to_string(),
            label: boot_name(),
            fs: f.fs.to_uppercase(),
            removable: false,
            total: f.total,
            free: f.free,
        });
    }
    let Ok(list) = std::fs::read_dir("/Volumes") else { return out };
    for e in list.flatten() {
        // The start disk is listed here too, as a link to "/".
        if !e.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let path = e.path();
        let Some(f) = statfs(&path) else { continue };
        // Network shares and empty mount points.
        if !f.local || f.total == 0 {
            continue;
        }
        out.push(Drive {
            path: path.display().to_string(),
            label: e.file_name().to_string_lossy().into_owned(),
            fs: f.fs.to_uppercase(),
            removable: true,
            total: f.total,
            free: f.free,
        });
    }
    out
}

/// The macOS folder picker. Cancel gives None.
pub fn pick_folder(_owner: Option<isize>) -> Result<Option<String>, String> {
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", r#"POSIX path of (choose folder with prompt "Pick a folder to scan")"#])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        // -128 is "User canceled".
        return if err.contains("-128") { Ok(None) } else { Err(err.trim().to_string()) };
    }
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() {
        return Ok(None);
    }
    // "/Users/me/Movies/" -> "/Users/me/Movies", but "/" stays.
    let trimmed = path.trim_end_matches('/');
    Ok(Some(if trimmed.is_empty() { "/".into() } else { trimmed.into() }))
}

/// Moves a file or folder to the Trash, as Finder does: it can be put back from there.
pub fn recycle(path: &Path) -> Result<(), String> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.display().to_string()));
    let fm = NSFileManager::defaultManager();
    #[allow(unused_unsafe)]
    let res = unsafe { fm.trashItemAtURL_resultingItemURL_error(&url, None) };
    res.map_err(|e| e.localizedDescription().to_string())
}

/// Shows the item selected in a Finder window.
pub fn reveal(path: &Path) -> Result<(), String> {
    Command::new("/usr/bin/open").arg("-R").arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn admin() -> bool {
    false
}

/// Opens Privacy & Security > Full Disk Access in System Settings.
pub fn open_full_disk_access() -> Result<(), String> {
    Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
