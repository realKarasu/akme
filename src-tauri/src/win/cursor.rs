//! The mouse pointer: Akmē draws the pointer shapes, this writes them as .cur files in
//! %APPDATA%\Akme\cursors and tells Windows to use them, for this user only.
//!
//! It also takes a pointer pack someone downloaded (a folder of .cur and .ani files) and
//! copies it to %APPDATA%\Akme\cursors\imported-<time>.
//!
//! What Windows had before (the pointer files and the pointer size) goes to
//! %APPDATA%\Akme\cursor-backup.json the first time, and "Windows pointer" puts it back.

use super::cursor_pack::{self, PackEntry, ALL_ROLES};
use crate::settings::{data_dir, write_json_atomic};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETCURSORS, SYSTEM_PARAMETERS_INFO_ACTION,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};
use winreg::enums::{RegType, HKEY_CURRENT_USER, KEY_READ};
use winreg::{RegKey, RegValue};

const CURSORS: &str = r"Control Panel\Cursors";
const ACCESSIBILITY: &str = r"Software\Microsoft\Accessibility";
/// Sets the pointer size the way the Settings app does. Not in the Windows headers.
const SPI_SETCURSORSIZE: u32 = 0x2029;

/// The pointer shapes Akmē draws, by their name in the registry. The busy pointers stay the
/// Windows ones: they are animated.
pub const ROLES: [&str; 10] = ["Arrow", "Hand", "IBeam", "Crosshair", "SizeWE", "SizeNS", "SizeNWSE", "SizeNESW", "SizeAll", "No"];

/// One picture of a pointer shape: `size` pixels square, 4 bytes a pixel (red, green, blue,
/// alpha) in base64, and the pixel that clicks.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorImage {
    pub size: u32,
    pub hot_x: u32,
    pub hot_y: u32,
    pub rgba: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorRole {
    pub role: String,
    pub images: Vec<CursorImage>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorStatus {
    /// Windows uses Akmē's pointer right now.
    pub applied: bool,
    /// The name of the imported pack in use, None when it is the pointer drawn in Akmē.
    pub pack: Option<String>,
}

/// One file of a pointer pack, as the page read it: its path inside the folder and its bytes.
#[derive(Clone, Debug, Deserialize)]
pub struct PackFile {
    pub path: String,
    /// Base64.
    pub data: String,
}

/// Bigger than any real pointer file, an animated one included.
const MAX_FILE: usize = 4 << 20;
const MAX_PACK: usize = 64 << 20;
const IMPORTED: &str = "imported-";

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SavedValue {
    name: String,
    /// None: the value was not there.
    text: Option<String>,
    /// REG_EXPAND_SZ, the kind Windows uses for pointer files.
    expand: bool,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Backup {
    values: Vec<SavedValue>,
    base_size: Option<u32>,
    scheme_source: Option<u32>,
    accessibility_size: Option<u32>,
}

fn backup_path() -> PathBuf {
    data_dir().join("cursor-backup.json")
}

fn cursor_dir() -> PathBuf {
    data_dir().join("cursors")
}

/// Holds the name of the imported pack in use.
fn pack_path() -> PathBuf {
    data_dir().join("cursor-pack.txt")
}

fn key() -> Result<RegKey, String> {
    RegKey::predef(HKEY_CURRENT_USER).create_subkey(CURSORS).map(|(k, _)| k).map_err(|e| e.to_string())
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().chain(std::iter::once(0)).flat_map(|c| c.to_le_bytes()).collect()
}

fn set_path(key: &RegKey, name: &str, text: &str) -> Result<(), String> {
    key.set_raw_value(name, &RegValue { bytes: wide(text), vtype: RegType::REG_EXPAND_SZ }).map_err(|e| e.to_string())
}

fn read_saved(key: &RegKey, name: &str) -> SavedValue {
    let expand = key.get_raw_value(name).map(|v| v.vtype == RegType::REG_EXPAND_SZ).unwrap_or(true);
    SavedValue { name: name.into(), text: key.get_value::<String, _>(name).ok(), expand }
}

/// The text values Akmē changes: every pointer and the scheme name (the default value).
fn saved_names() -> impl Iterator<Item = &'static str> {
    ALL_ROLES.into_iter().chain([""])
}

fn restore(key: &RegKey, v: &SavedValue) -> Result<(), String> {
    match &v.text {
        Some(text) if v.expand => set_path(key, &v.name, text),
        Some(text) => key.set_value(&v.name, text).map_err(|e| e.to_string()),
        None => {
            let _ = key.delete_value(&v.name);
            Ok(())
        }
    }
}

/// Saves what Windows has the first time. A backup from an older Akmē, made when it only
/// changed ten pointers, gets the others now: Akmē never touched them.
fn ensure_backup(key: &RegKey) -> Result<Backup, String> {
    let saved = std::fs::read_to_string(backup_path()).ok().and_then(|t| serde_json::from_str::<Backup>(&t).ok());
    let fresh = saved.is_none();
    let mut backup = saved.unwrap_or_else(|| Backup {
        values: Vec::new(),
        base_size: key.get_value::<u32, _>("CursorBaseSize").ok(),
        scheme_source: key.get_value::<u32, _>("Scheme Source").ok(),
        accessibility_size: RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(ACCESSIBILITY, KEY_READ)
            .ok()
            .and_then(|k| k.get_value::<u32, _>("CursorSize").ok()),
    });
    let missing: Vec<SavedValue> =
        saved_names().filter(|n| !backup.values.iter().any(|v| v.name == *n)).map(|n| read_saved(key, n)).collect();
    if fresh || !missing.is_empty() {
        backup.values.extend(missing);
        write_json_atomic(&backup_path(), &backup).map_err(|e| format!("Akmē could not save your current pointer: {e}"))?;
    }
    Ok(backup)
}

/// Deletes the imported packs, all but `keep`.
fn remove_imported(keep: Option<&Path>) {
    let Ok(dir) = std::fs::read_dir(cursor_dir()) else { return };
    for entry in dir.flatten() {
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with(IMPORTED) && Some(path.as_path()) != keep {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

fn reload() {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
    }
}

fn set_size(size: u32) {
    unsafe {
        let _ = SystemParametersInfoW(
            SYSTEM_PARAMETERS_INFO_ACTION(SPI_SETCURSORSIZE),
            0,
            Some(size as usize as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(SPIF_UPDATEINIFILE.0),
        );
    }
}

/// Builds a .cur file from pictures of one shape. Each picture becomes a 32-bit image with
/// its transparency, and Windows picks the one closest to the pointer size.
pub fn cur_file(images: &[(u32, u32, u32, Vec<u8>)]) -> Result<Vec<u8>, String> {
    if images.is_empty() || images.len() > 16 {
        return Err("A pointer needs between 1 and 16 pictures.".into());
    }
    let mut blobs = Vec::new();
    for (size, _, _, rgba) in images {
        let n = *size as usize;
        if !(16..=256).contains(&n) || rgba.len() != n * n * 4 {
            return Err("A pointer picture has the wrong size.".into());
        }
        let mask_row = n.div_ceil(32) * 4;
        let mut b = Vec::with_capacity(40 + n * n * 4 + mask_row * n);
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&(n as i32).to_le_bytes());
        // Twice the height: the colour picture, then the mask.
        b.extend_from_slice(&(n as i32 * 2).to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&32u16.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&((n * n * 4 + mask_row * n) as u32).to_le_bytes());
        b.extend_from_slice(&[0u8; 16]);
        // Rows from the bottom up, blue green red alpha.
        for y in (0..n).rev() {
            for x in 0..n {
                let p = &rgba[(y * n + x) * 4..][..4];
                b.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
            }
        }
        for y in (0..n).rev() {
            let mut row = vec![0u8; mask_row];
            for x in 0..n {
                if rgba[(y * n + x) * 4 + 3] == 0 {
                    row[x / 8] |= 0x80 >> (x % 8);
                }
            }
            b.extend_from_slice(&row);
        }
        blobs.push(b);
    }
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len();
    for ((size, hot_x, hot_y, _), blob) in images.iter().zip(&blobs) {
        // 0 stands for 256 in the one-byte size.
        let side = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[side, side, 0, 0]);
        out.extend_from_slice(&((*hot_x).min(size - 1) as u16).to_le_bytes());
        out.extend_from_slice(&((*hot_y).min(size - 1) as u16).to_le_bytes());
        out.extend_from_slice(&(blob.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += blob.len();
    }
    for blob in blobs {
        out.extend_from_slice(&blob);
    }
    Ok(out)
}

pub fn status() -> CursorStatus {
    let applied = backup_path().exists();
    let pack =
        if applied { std::fs::read_to_string(pack_path()).ok().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) } else { None };
    CursorStatus { applied, pack }
}

/// Writes the pointer files and makes Windows use them at `size` pixels (32 to 256).
pub fn apply(roles: &[CursorRole], size: u32) -> Result<CursorStatus, String> {
    let dir = cursor_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Akmē could not make its pointer folder: {e}"))?;
    let mut files = Vec::new();
    for role in roles {
        let Some(name) = ROLES.iter().find(|r| **r == role.role) else { continue };
        let mut images = Vec::new();
        for img in &role.images {
            let rgba = base64::engine::general_purpose::STANDARD
                .decode(&img.rgba)
                .map_err(|_| "A pointer picture did not arrive whole.".to_string())?;
            images.push((img.size, img.hot_x, img.hot_y, rgba));
        }
        let path = dir.join(format!("{name}.cur"));
        std::fs::write(&path, cur_file(&images)?).map_err(|e| format!("Akmē could not write {}: {e}", path.display()))?;
        files.push((*name, path));
    }
    if files.is_empty() {
        return Err("There is no pointer to apply.".into());
    }

    let key = key()?;
    let backup = ensure_backup(&key)?;
    // The pointers Akmē does not draw go back to what they were, in case a pack had them.
    for v in backup.values.iter().filter(|v| !v.name.is_empty() && !ROLES.contains(&v.name.as_str())) {
        restore(&key, v)?;
    }
    for (name, path) in &files {
        set_path(&key, name, &path.to_string_lossy())?;
    }
    let _ = key.set_value("", &"Akme");
    let _ = key.set_value("Scheme Source", &1u32);
    reload();
    let size = size.clamp(32, 256);
    set_size(size);
    if let Ok((k, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(ACCESSIBILITY) {
        // The slider in Windows Settings: 1 is 32 pixels, each step adds 16.
        let _ = k.set_value("CursorSize", &((size - 32) / 16 + 1).min(15));
    }
    let _ = std::fs::remove_file(pack_path());
    remove_imported(None);
    Ok(status())
}

/// Makes a downloaded pointer pack the Windows pointer. `folder` is the name of the folder
/// picked, used when the pack does not name itself. The pointer size stays as it is.
pub fn import(folder: &str, files: &[PackFile]) -> Result<CursorStatus, String> {
    let mut total = 0;
    let mut decoded = Vec::new();
    for f in files {
        if f.data.len() > MAX_FILE / 3 * 4 + 8 {
            continue;
        }
        let Ok(data) = base64::engine::general_purpose::STANDARD.decode(&f.data) else { continue };
        total += data.len();
        if total > MAX_PACK {
            return Err("This folder is too big for a pointer pack.".into());
        }
        decoded.push((f.path.replace('\\', "/"), data));
    }
    let entries: Vec<PackEntry> = decoded.iter().map(|(path, data)| PackEntry { path, data }).collect();
    let found = cursor_pack::map(&entries);
    if found.roles.is_empty() {
        return Err("Akmē found no Windows pointer files (.cur or .ani) in this folder.".into());
    }
    let name = cursor_pack::clean_name(found.name.as_deref().unwrap_or(folder));

    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let dir = cursor_dir().join(format!("{IMPORTED}{stamp}"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("Akmē could not make its pointer folder: {e}"))?;
    let mut files = Vec::new();
    for (role, i) in &found.roles {
        let data = entries[*i].data;
        let Some(kind) = cursor_pack::kind(data) else { continue };
        let path = dir.join(format!("{role}.{}", kind.ext()));
        if let Err(e) = std::fs::write(&path, data) {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(format!("Akmē could not write {}: {e}", path.display()));
        }
        files.push((*role, path));
    }

    let key = key()?;
    let backup = ensure_backup(&key)?;
    // Pointers the pack leaves out get back what Windows had, not the drawn ones.
    for v in backup.values.iter().filter(|v| !v.name.is_empty() && !files.iter().any(|(r, _)| *r == v.name)) {
        restore(&key, v)?;
    }
    for (role, path) in &files {
        set_path(&key, role, &path.to_string_lossy())?;
    }
    let _ = key.set_value("", &name);
    let _ = key.set_value("Scheme Source", &1u32);
    reload();
    let _ = std::fs::write(pack_path(), &name);
    remove_imported(Some(&dir));
    Ok(status())
}

/// Puts back the pointer Windows had before Akmē changed it.
pub fn reset() -> Result<CursorStatus, String> {
    let Some(backup) = std::fs::read_to_string(backup_path()).ok().and_then(|t| serde_json::from_str::<Backup>(&t).ok()) else {
        let _ = std::fs::remove_file(backup_path());
        let _ = std::fs::remove_file(pack_path());
        return Ok(status());
    };
    let key = key()?;
    for v in &backup.values {
        restore(&key, v)?;
    }
    match backup.scheme_source {
        Some(n) => {
            let _ = key.set_value("Scheme Source", &n);
        }
        None => {
            let _ = key.delete_value("Scheme Source");
        }
    }
    reload();
    set_size(backup.base_size.unwrap_or(32).clamp(32, 256));
    if let Ok((k, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(ACCESSIBILITY) {
        match backup.accessibility_size {
            Some(n) => {
                let _ = k.set_value("CursorSize", &n);
            }
            None => {
                let _ = k.delete_value("CursorSize");
            }
        }
    }
    let _ = std::fs::remove_file(backup_path());
    let _ = std::fs::remove_file(pack_path());
    remove_imported(None);
    Ok(status())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Changes the pointer of this PC for a moment and puts it back:
    /// `cargo test pointer_round_trip_here -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn pointer_round_trip_here() {
        assert!(!status().applied, "Akmē's pointer is already in use, reset it first");
        let read = || {
            let k = key().unwrap();
            let mut v: Vec<(String, String)> = k.enum_values().filter_map(|r| r.ok()).map(|(n, d)| (n, format!("{d:?}"))).collect();
            v.sort();
            v
        };
        let before = read();
        let mut rgba = vec![0u8; 32 * 32 * 4];
        for px in rgba.chunks_mut(4).take(32 * 8) {
            px.copy_from_slice(&[255, 0, 200, 255]);
        }
        let img = CursorImage { size: 32, hot_x: 0, hot_y: 0, rgba: base64::engine::general_purpose::STANDARD.encode(&rgba) };
        let st = apply(&[CursorRole { role: "Arrow".into(), images: vec![img] }], 32).unwrap();
        assert!(st.applied);
        let during = read();
        assert_ne!(before, during);
        println!("arrow now: {:?}", during.iter().find(|(n, _)| n == "Arrow"));
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(!reset().unwrap().applied);
        assert_eq!(before, read(), "the pointer values are not what they were");
    }

    #[test]
    fn cur_file_layout() {
        let mut rgba = vec![0u8; 32 * 32 * 4];
        // One opaque red pixel in the top left corner.
        rgba[..4].copy_from_slice(&[255, 0, 0, 255]);
        let file = cur_file(&[(32, 3, 5, rgba)]).unwrap();
        assert_eq!(&file[..6], &[0, 0, 2, 0, 1, 0]);
        assert_eq!(&file[6..8], &[32, 32]);
        assert_eq!(u16::from_le_bytes([file[10], file[11]]), 3);
        assert_eq!(u16::from_le_bytes([file[12], file[13]]), 5);
        let len = u32::from_le_bytes(file[14..18].try_into().unwrap()) as usize;
        let at = u32::from_le_bytes(file[18..22].try_into().unwrap()) as usize;
        assert_eq!(at, 22);
        assert_eq!(len, 40 + 32 * 32 * 4 + 4 * 32);
        assert_eq!(file.len(), at + len);
        // Height is doubled, 32 bits a pixel.
        assert_eq!(i32::from_le_bytes(file[at + 8..at + 12].try_into().unwrap()), 64);
        assert_eq!(u16::from_le_bytes([file[at + 14], file[at + 15]]), 32);
        // The top row is stored last: blue, green, red, alpha.
        let top = at + 40 + 31 * 32 * 4;
        assert_eq!(&file[top..top + 4], &[0, 0, 255, 255]);
        // Its mask bit is clear (drawn), the next one is set (see-through).
        let mask_top = at + 40 + 32 * 32 * 4 + 31 * 4;
        assert_eq!(file[mask_top], 0x7f);
    }

    #[test]
    fn cur_file_refuses_wrong_sizes() {
        assert!(cur_file(&[]).is_err());
        assert!(cur_file(&[(32, 0, 0, vec![0; 10])]).is_err());
        assert!(cur_file(&[(8, 0, 0, vec![0; 8 * 8 * 4])]).is_err());
    }

    #[test]
    fn several_sizes_follow_each_other() {
        let file = cur_file(&[(32, 0, 0, vec![0; 32 * 32 * 4]), (48, 47, 99, vec![0; 48 * 48 * 4])]).unwrap();
        assert_eq!(file[4], 2);
        let second = u32::from_le_bytes(file[34..38].try_into().unwrap()) as usize;
        assert_eq!(second, 38 + 40 + 32 * 32 * 4 + 4 * 32);
        // The hot spot never leaves the picture.
        assert_eq!(u16::from_le_bytes([file[28], file[29]]), 47);
    }
}
