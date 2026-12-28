//! Overwrite and delete selected files and directories.

use crate::plat;
use rsa::rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

const CHUNK_BYTES: usize = 256 * 1024;

/// Overwrite schedule applied to each file before truncation and unlinking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShredMethod {
    /// Single pass of zeros (`0x00`).
    Quick,
    /// Three passes: `0x00`, `0xFF`, then cryptographic random bytes.
    #[default]
    Standard,
    /// Seven passes: `0x55`, `0xAA`, random, `0x00`, `0xFF`, random, random.
    Thorough,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassFill {
    Byte(u8),
    Random,
}

impl ShredMethod {
    /// The ordered overwrite passes for this method.
    pub fn passes(self) -> &'static [PassFill] {
        match self {
            ShredMethod::Quick => &[PassFill::Byte(0x00)],
            ShredMethod::Standard => &[PassFill::Byte(0x00), PassFill::Byte(0xFF), PassFill::Random],
            ShredMethod::Thorough => &[
                PassFill::Byte(0x55),
                PassFill::Byte(0xAA),
                PassFill::Random,
                PassFill::Byte(0x00),
                PassFill::Byte(0xFF),
                PassFill::Random,
                PassFill::Random,
            ],
        }
    }
}

/// One file or folder queued for shredding.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShredTarget {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub bytes: u64,
    pub files: u64,
    pub streams: u32,
}

/// Inspection report before shredding starts.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShredPlan {
    pub targets: Vec<ShredTarget>,
    pub rejected: Vec<String>,
}

/// Choices sent by the File Shredder page when confirming destruction.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShredRequest {
    pub paths: Vec<String>,
    #[serde(default)]
    pub method: ShredMethod,
}

/// Live progress event emitted on `"shred-progress"`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShredProgress {
    pub stage: String,
    pub label: String,
    pub pass: u32,
    pub total_passes: u32,
    pub done_files: u64,
    pub total_files: u64,
}

/// Summary returned once shredding finishes.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShredResult {
    pub files_shredded: u64,
    pub folders_removed: u64,
    pub bytes_wiped: u64,
    pub streams_wiped: u32,
    pub errors: Vec<String>,
}

const PROTECTED_ROOT_FILES: &[&str] =
    &["pagefile.sys", "hiberfil.sys", "swapfile.sys", "bootmgr", "bootnxt", "ntldr", "io.sys", "msdos.sys"];

const PROTECTED_TREES: &[&str] = &[
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "system volume information",
    "$recycle.bin",
    "recovery",
    "perflogs",
    "efi",
    "boot",
];

const PROTECTED_USER_ROOTS: &[&str] = &[
    "appdata",
    "desktop",
    "documents",
    "downloads",
    "pictures",
    "music",
    "videos",
    "favorites",
    "links",
    "contacts",
    "saved games",
    "onedrive",
];

fn normalized_parts(path: &Path) -> Option<Vec<String>> {
    if !path.is_absolute() {
        return None;
    }
    let raw = path.to_string_lossy();
    if raw.starts_with(r"\\.\") {
        return None;
    }
    let mut out = Vec::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => out.push(p.as_os_str().to_string_lossy().trim_start_matches(r"\\?\").to_lowercase()),
            Component::RootDir => {}
            Component::CurDir | Component::ParentDir => return None,
            Component::Normal(n) => out.push(n.to_string_lossy().to_lowercase()),
        }
    }
    Some(out)
}

/// Checks whether `path` is safe for user-initiated shredding, returning a refusal reason when
/// it points at a drive root, an OS tree, a top-level user profile folder, or Akmē itself.
pub fn refusal_reason(path: &Path, extra_protected: &[PathBuf]) -> Option<String> {
    let Some(parts) = normalized_parts(path) else {
        return Some("Relative or device paths cannot be shredded.".into());
    };
    if parts.len() <= 1 {
        return Some("A whole drive cannot be shredded.".into());
    }
    let first = parts.get(1).map(String::as_str).unwrap_or_default();
    if parts.len() == 2 && PROTECTED_ROOT_FILES.contains(&first) {
        return Some("System boot and paging files cannot be shredded.".into());
    }
    if PROTECTED_TREES.contains(&first) {
        return Some("Windows, Program Files and system folders are protected.".into());
    }
    if first == "users" {
        if parts.len() <= 3 {
            return Some("A whole user account folder cannot be shredded.".into());
        }
        let sub = parts.get(3).map(String::as_str).unwrap_or_default();
        if parts.len() == 4 && PROTECTED_USER_ROOTS.contains(&sub) {
            return Some("Top-level profile folders (Desktop, Documents, Downloads, AppData) cannot be shredded whole.".into());
        }
        if sub == "appdata" && parts.len() <= 5 {
            return Some("AppData root folders cannot be shredded whole.".into());
        }
    }
    for guard in extra_protected {
        if let Some(g_parts) = normalized_parts(guard) {
            let overlaps = (parts.len() >= g_parts.len() && parts[..g_parts.len()] == g_parts[..])
                || (g_parts.len() > parts.len() && g_parts[..parts.len()] == parts[..]);
            if overlaps {
                return Some("Akmē will not shred its own program or settings folder.".into());
            }
        }
    }
    None
}

fn protected_self_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![crate::settings::data_dir()];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.to_path_buf());
        } else {
            dirs.push(exe);
        }
    }
    dirs
}

/// Files, symlinks and bottom-up directories collected under a target path.
#[derive(Default)]
pub struct CollectedEntries {
    pub files: Vec<(PathBuf, u64)>,
    pub links: Vec<PathBuf>,
    pub dirs: Vec<PathBuf>,
}

fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

/// Walks a target path without following symlinks, collecting files and bottom-up directories.
pub fn collect_entries(root: &Path) -> Result<CollectedEntries, String> {
    let meta = fs::symlink_metadata(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let mut out = CollectedEntries::default();
    if is_link(&meta) {
        out.links.push(root.to_path_buf());
        return Ok(out);
    }
    if !meta.is_dir() {
        out.files.push((root.to_path_buf(), meta.len()));
        return Ok(out);
    }
    let mut stack = vec![root.to_path_buf()];
    out.dirs.push(root.to_path_buf());
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
            let path = entry.path();
            let emeta = fs::symlink_metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let ft = emeta.file_type();
            if is_link(&emeta) {
                out.links.push(path);
            } else if ft.is_dir() {
                out.dirs.push(path.clone());
                stack.push(path);
            } else {
                out.files.push((path, emeta.len()));
            }
        }
    }
    out.dirs.reverse();
    Ok(out)
}

/// Overwrites an open file's `len` bytes in place using the passes of `method`, syncing each pass.
pub fn overwrite_passes(path: &Path, len: u64, method: ShredMethod, on_pass: &mut dyn FnMut(u32, u32)) -> Result<(), String> {
    let passes = method.passes();
    let total = u32::try_from(passes.len()).unwrap_or(1);
    let mut file = OpenOptions::new().read(true).write(true).open(path).map_err(|e| format!("{}: {e}", path.display()))?;

    if len > 0 {
        let mut buf = vec![0u8; CHUNK_BYTES];
        for (idx, fill) in passes.iter().enumerate() {
            on_pass(u32::try_from(idx + 1).unwrap_or(1), total);
            file.seek(SeekFrom::Start(0)).map_err(|e| format!("{}: {e}", path.display()))?;
            if let PassFill::Byte(b) = fill {
                buf.fill(*b);
            }
            let mut left = len;
            while left > 0 {
                let n = usize::try_from(left.min(CHUNK_BYTES as u64)).unwrap_or(CHUNK_BYTES);
                if *fill == PassFill::Random {
                    OsRng.fill_bytes(&mut buf[..n]);
                }
                file.write_all(&buf[..n]).map_err(|e| format!("{}: {e}", path.display()))?;
                left -= n as u64;
            }
            file.flush().map_err(|e| format!("{}: {e}", path.display()))?;
            file.sync_all().map_err(|e| format!("{}: {e}", path.display()))?;
        }
    } else {
        on_pass(total, total);
    }

    file.set_len(0).map_err(|e| format!("{}: {e}", path.display()))?;
    file.sync_all().map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(())
}

pub fn shred_single_file(path: &Path, method: ShredMethod, on_pass: &mut dyn FnMut(u32, u32)) -> Result<(u64, u32), String> {
    let len = fs::symlink_metadata(path).map(|m| m.len()).map_err(|e| format!("{}: {e}", path.display()))?;
    plat::shredder::validate_file(path)?;
    overwrite_passes(path, len, method, on_pass)?;
    let streams = plat::shredder::prepare_and_wipe_streams(path);
    fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((len, streams))
}

fn deduplicate_targets(paths: &[String], guards: &[PathBuf]) -> (Vec<PathBuf>, Vec<String>) {
    let mut accepted: Vec<PathBuf> = Vec::new();
    let mut rejected = Vec::new();
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let p = PathBuf::from(trimmed);
        if let Some(reason) = refusal_reason(&p, guards) {
            rejected.push(format!("{trimmed}: {reason}"));
            continue;
        }
        if fs::symlink_metadata(&p).is_err() {
            rejected.push(format!("{trimmed}: does not exist any more."));
            continue;
        }
        if let Err(reason) =
            fs::canonicalize(&p).map_err(|e| e.to_string()).and_then(|resolved| refusal_reason(&resolved, guards).map_or(Ok(()), Err))
        {
            rejected.push(format!("{trimmed}: {reason}"));
            continue;
        }
        let lower = p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
        let covered = accepted.iter().any(|existing| {
            let ex = existing.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
            lower == ex || lower.strip_prefix(&ex).is_some_and(|r| r.starts_with(['\\', '/']))
        });
        if covered {
            continue;
        }
        accepted.retain(|existing| {
            let ex = existing.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
            !ex.strip_prefix(&lower).is_some_and(|r| r.starts_with(['\\', '/']))
        });
        accepted.push(p);
    }
    (accepted, rejected)
}

/// Measures the targets.
pub fn inspect(paths: &[String]) -> ShredPlan {
    let guards = protected_self_dirs();
    let (accepted, mut rejected) = deduplicate_targets(paths, &guards);
    let mut targets = Vec::new();
    for path in &accepted {
        let collected = match collect_entries(path) {
            Ok(c) => c,
            Err(e) => {
                rejected.push(e);
                continue;
            }
        };
        {
            let is_dir = fs::symlink_metadata(path).map(|m| m.file_type().is_dir()).unwrap_or(false);
            let bytes: u64 = collected.files.iter().map(|(_, len)| *len).sum();
            let streams: u32 = collected.files.iter().map(|(f, _)| plat::shredder::count_streams(f)).sum();
            let count = (collected.files.len() + collected.links.len()) as u64;
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
            targets.push(ShredTarget {
                path: path.display().to_string(),
                name,
                is_dir,
                bytes,
                files: count.max(u64::from(!is_dir)),
                streams,
            });
        }
    }
    ShredPlan { targets, rejected }
}

/// Executes secure multi-pass destruction of `req.paths`.
pub fn run(req: ShredRequest, progress: impl Fn(ShredProgress)) -> ShredResult {
    let mut res = ShredResult::default();
    let guards = protected_self_dirs();
    let (accepted, rejected) = deduplicate_targets(&req.paths, &guards);
    res.errors.extend(rejected);

    let mut all_files: Vec<(PathBuf, u64)> = Vec::new();
    let mut all_links: Vec<PathBuf> = Vec::new();
    let mut all_dirs: Vec<PathBuf> = Vec::new();

    for target in &accepted {
        match collect_entries(target) {
            Ok(collected) => {
                all_files.extend(collected.files);
                all_links.extend(collected.links);
                all_dirs.extend(collected.dirs);
            }
            Err(e) => res.errors.push(e),
        }
    }

    let total_files = all_files.len() as u64;
    let total_passes = u32::try_from(req.method.passes().len()).unwrap_or(1);

    for (idx, (file, _)) in all_files.iter().enumerate() {
        let done = idx as u64;
        let label = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| file.display().to_string());
        let mut report_pass = |pass: u32, passes: u32| {
            progress(ShredProgress {
                stage: "overwrite".into(),
                label: format!("Overwriting {label} (pass {pass}/{passes})..."),
                pass,
                total_passes: passes,
                done_files: done,
                total_files,
            });
        };
        match shred_single_file(file, req.method, &mut report_pass) {
            Ok((bytes, streams)) => {
                res.files_shredded += 1;
                res.bytes_wiped += bytes;
                res.streams_wiped += streams;
            }
            Err(e) => res.errors.push(e),
        }
    }

    for link in &all_links {
        let removed = fs::remove_file(link).or_else(|_| fs::remove_dir(link));
        if let Err(e) = removed {
            res.errors.push(format!("{}: {e}", link.display()));
        }
    }

    for dir in &all_dirs {
        match fs::remove_dir(dir) {
            Ok(()) => res.folders_removed += 1,
            Err(e) => res.errors.push(format!("{}: {e}", dir.display())),
        }
    }

    progress(ShredProgress {
        stage: "done".into(),
        label: "Done.".into(),
        pass: total_passes,
        total_passes,
        done_files: total_files,
        total_files,
    });
    res
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn refuses_system_roots_and_own_folders_while_allowing_user_files() {
        let own = vec![PathBuf::from(r"C:\Users\me\AppData\Roaming\Akme")];
        assert!(refusal_reason(Path::new(r"C:\"), &own).is_some());
        assert!(refusal_reason(Path::new(r"C:\Windows\System32\cmd.exe"), &own).is_some());
        assert!(refusal_reason(Path::new(r"C:\Program Files\SomeApp\app.exe"), &own).is_some());
        assert!(refusal_reason(Path::new(r"C:\pagefile.sys"), &own).is_some());
        assert!(refusal_reason(Path::new(r"C:\Users\me"), &own).is_some());
        assert!(refusal_reason(Path::new(r"C:\Users\me\Desktop"), &own).is_some());
        assert!(refusal_reason(Path::new(r"C:\Users\me\AppData\Roaming\Akme\settings.json"), &own).is_some());
        assert!(refusal_reason(Path::new("relative/secret.txt"), &own).is_some());

        assert_eq!(refusal_reason(Path::new(r"C:\Users\me\Desktop\secret.pdf"), &own), None);
        assert_eq!(refusal_reason(Path::new(r"C:\Users\me\Downloads\portable-tool.exe"), &own), None);
        assert_eq!(refusal_reason(Path::new(r"D:\Vault\ProjectX"), &own), None);
    }

    #[test]
    fn shreds_files_and_nested_folders_leaving_nothing_behind() {
        let dir = std::env::temp_dir().join(format!("akme-shred-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let vault = dir.join("secret_folder");
        fs::create_dir_all(vault.join("inner")).unwrap();
        fs::write(vault.join("doc.txt"), b"top secret payload 1234567890").unwrap();
        fs::write(vault.join("inner/empty.bin"), b"").unwrap();

        let alias = dir.join("alias.txt");
        fs::hard_link(vault.join("doc.txt"), &alias).unwrap();
        assert!(shred_single_file(&alias, ShredMethod::Quick, &mut |_, _| {}).is_err());
        assert_eq!(fs::read(&alias).unwrap(), b"top secret payload 1234567890");
        fs::remove_file(alias).unwrap();

        let mut seen_passes = Vec::new();
        let (bytes, _) = shred_single_file(&vault.join("doc.txt"), ShredMethod::Standard, &mut |p, total| {
            seen_passes.push((p, total));
        })
        .unwrap();
        assert_eq!(bytes, 29);
        assert_eq!(seen_passes, vec![(1, 3), (2, 3), (3, 3)]);
        assert!(!vault.join("doc.txt").exists());

        fs::write(vault.join("second.bin"), [0xAB; 4096]).unwrap();
        let res = run(ShredRequest { paths: vec![vault.display().to_string()], method: ShredMethod::Quick }, |_| {});
        assert!(res.errors.is_empty(), "errors: {:?}", res.errors);
        assert_eq!(res.files_shredded, 2);
        assert_eq!(res.folders_removed, 2);
        assert!(!vault.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
