//! The Disk space page's commands. One scan is kept in memory at a time; ids the page holds
//! belong to it, so every call names the scan it means and an old one is refused.

use super::{walk, Children, Crumb, Drive, FileInfo, MapNode, NodeInfo, Progress, Tree, TypeInfo};
use crate::plat::diskmap as sys;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, WebviewWindow};

const PROGRESS: &str = "disk-progress";
/// Rows of a folder the tree list gets at once.
const CHILD_LIMIT: usize = 500;
const LARGEST: usize = 200;
const TYPES: usize = 150;

struct Scan {
    id: u32,
    tree: Tree,
    largest: Option<Vec<FileInfo>>,
    types: Option<Vec<TypeInfo>>,
}

static SCAN: Mutex<Option<Scan>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
static NEXT_ID: AtomicU32 = AtomicU32::new(1);

fn state() -> MutexGuard<'static, Option<Scan>> {
    SCAN.lock().unwrap_or_else(|e| e.into_inner())
}

fn with_scan<T>(scan: u32, id: u32, f: impl FnOnce(&mut Scan) -> T) -> Result<T, String> {
    let mut s = state();
    match s.as_mut() {
        Some(sc) if sc.id == scan && sc.tree.valid(id) => Ok(f(sc)),
        Some(sc) if sc.id == scan => Err("This item is no longer there.".into()),
        _ => Err("This scan is no longer in memory. Scan again.".into()),
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|_| "The scan stopped unexpectedly.".to_string())
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressEvent {
    files: u64,
    folders: u64,
    bytes: u64,
    current: String,
    seconds: f64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    scan: u32,
    path: String,
    root: NodeInfo,
    folders: u64,
    /// Folders Akmē was not allowed to open.
    denied: u64,
    seconds: f64,
    admin: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapView {
    path: String,
    trail: Vec<Crumb>,
    map: MapNode,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteResult {
    freed: u64,
    root: NodeInfo,
}

/// Clears RUNNING however the scan ends.
struct Running;
impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::SeqCst);
    }
}

#[tauri::command]
pub async fn disk_drives() -> Vec<Drive> {
    blocking(sys::drives).await.unwrap_or_default()
}

/// The system folder picker, with Akmē's window as its owner.
#[tauri::command]
pub async fn disk_pick_folder(window: WebviewWindow) -> Result<Option<String>, String> {
    #[cfg(windows)]
    let owner = window.hwnd().ok().map(|h| h.0 as isize);
    #[cfg(not(windows))]
    let owner = {
        let _ = window;
        None
    };
    blocking(move || sys::pick_folder(owner)).await?
}

/// Scans a drive or folder. Progress arrives on "disk-progress"; disk_cancel stops it.
#[tauri::command]
pub async fn disk_scan(app: AppHandle, path: String) -> Result<ScanSummary, String> {
    let root = PathBuf::from(&path);
    if !root.is_absolute() || !root.is_dir() {
        return Err("This folder does not exist.".into());
    }
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("A scan is already running.".into());
    }
    let guard = Running;
    CANCEL.store(false, Ordering::SeqCst);
    // The old tree goes first: a full drive can hold millions of items.
    *state() = None;

    let progress = Arc::new(Progress::default());
    let done = Arc::new(AtomicBool::new(false));
    let started = Instant::now();
    {
        let (progress, done) = (progress.clone(), done.clone());
        std::thread::Builder::new()
            .name("akme-disk-progress".into())
            .spawn(move || {
                while !done.load(Ordering::Relaxed) {
                    let current = progress.current.lock().map(|c| c.clone()).unwrap_or_default();
                    let _ = app.emit(
                        PROGRESS,
                        ProgressEvent {
                            files: progress.files.load(Ordering::Relaxed),
                            folders: progress.folders.load(Ordering::Relaxed),
                            bytes: progress.bytes.load(Ordering::Relaxed),
                            current,
                            seconds: started.elapsed().as_secs_f64(),
                        },
                    );
                    std::thread::sleep(Duration::from_millis(150));
                }
            })
            .map_err(|e| e.to_string())?;
    }

    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(2, 16);
    let walked = {
        let progress = progress.clone();
        blocking(move || walk(&root, threads, sys::list_dir, &progress, &CANCEL)).await
    };
    done.store(true, Ordering::Relaxed);
    let tree = walked?.ok_or_else(|| "Scan stopped.".to_string())?;

    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let summary = ScanSummary {
        scan: id,
        path: tree.root_path().display().to_string(),
        root: tree.info(0),
        folders: tree.folder_count(),
        denied: tree.denied_count(),
        seconds: started.elapsed().as_secs_f64(),
        admin: sys::admin(),
    };
    *state() = Some(Scan { id, tree, largest: None, types: None });
    drop(guard);
    Ok(summary)
}

#[tauri::command]
pub async fn disk_cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// A folder's children for the tree list, largest first.
#[tauri::command]
pub async fn disk_children(scan: u32, id: u32) -> Result<Children, String> {
    blocking(move || with_scan(scan, id, |s| s.tree.children(id, CHILD_LIMIT))).await?
}

/// A folder and three levels below it for the treemap, without what is too small to draw.
#[tauri::command]
pub async fn disk_map(scan: u32, id: u32) -> Result<MapView, String> {
    blocking(move || {
        with_scan(scan, id, |s| {
            let t = &s.tree;
            let min = t.info(id).size / 4000;
            MapView { path: t.path(id).display().to_string(), trail: t.trail(id), map: t.map(id, 3, 150, min) }
        })
    })
    .await?
}

#[tauri::command]
pub async fn disk_largest(scan: u32) -> Result<Vec<FileInfo>, String> {
    blocking(move || with_scan(scan, 0, |s| s.largest.get_or_insert_with(|| s.tree.largest(LARGEST)).clone())).await?
}

#[tauri::command]
pub async fn disk_types(scan: u32) -> Result<Vec<TypeInfo>, String> {
    blocking(move || with_scan(scan, 0, |s| s.types.get_or_insert_with(|| s.tree.by_type(TYPES)).clone())).await?
}

#[tauri::command]
pub async fn disk_reveal(scan: u32, id: u32) -> Result<(), String> {
    let path = with_scan(scan, id, |s| s.tree.path(id))?;
    sys::reveal(&path)
}

/// Sends a file or folder to the Recycle Bin or the Trash, never deletes it outright.
#[tauri::command]
pub async fn disk_delete(scan: u32, id: u32) -> Result<DeleteResult, String> {
    if id == 0 {
        return Err("Akmē does not delete the folder you scanned.".into());
    }
    let (path, size) = with_scan(scan, id, |s| (s.tree.path(id), s.tree.info(id).size))?;
    if path.parent().is_none() {
        return Err("Akmē does not delete a whole drive.".into());
    }
    let target = path.clone();
    blocking(move || sys::recycle(&target)).await??;
    if path.exists() {
        return Err("It could not be moved to the bin.".into());
    }
    let mut s = state();
    let sc = s.as_mut().filter(|sc| sc.id == scan).ok_or("This scan is no longer in memory. Scan again.")?;
    sc.tree.remove(id);
    sc.largest = None;
    sc.types = None;
    Ok(DeleteResult { freed: size, root: sc.tree.info(0) })
}
