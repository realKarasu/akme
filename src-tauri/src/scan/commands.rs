//! The Virus scan page's commands. Slow work (hashing, Defender, the dialog) runs on blocking
//! threads; VirusTotal requests are async. The key never comes back to the page.

use super::defender::DefenderResult;
use super::history::{self, HistoryEntry};
use super::vt::{self, VtReport};
use super::{client, facts, sys, FileReport};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, WebviewWindow};

const PROGRESS: &str = "scan-progress";

fn no_key() -> String {
    "Save a VirusTotal key first.".into()
}

fn file_path(path: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(path);
    if !p.is_absolute() || !p.is_file() {
        return Err("This file does not exist any more.".into());
    }
    Ok(p)
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|_| "The scan stopped unexpectedly.".to_string())
}

/// The Windows Open dialog, with Akmē's window as its owner.
#[tauri::command]
pub async fn scan_pick(window: WebviewWindow) -> Result<Option<String>, String> {
    #[cfg(windows)]
    let owner = window.hwnd().ok().map(|h| h.0 as isize);
    #[cfg(not(windows))]
    let owner = {
        let _ = window;
        None
    };
    blocking(move || sys::dialog::pick(owner)).await?
}

/// Step 1 without Defender: hashes, type, PE details and the signature.
#[tauri::command]
pub async fn scan_file(path: String) -> Result<FileReport, String> {
    let p = file_path(&path)?;
    blocking(move || {
        let mut report = facts::analyze(&p)?;
        report.signature = Some(sys::trust::signature(&p, report.size));
        Ok(report)
    })
    .await?
}

/// Microsoft Defender's verdict on the file, saved in the history.
#[tauri::command]
pub async fn scan_defender(path: String, sha256: String) -> Result<DefenderResult, String> {
    let p = file_path(&path)?;
    let result = blocking({
        let p = p.clone();
        move || sys::defender_scan(&p)
    })
    .await?;
    if vt::valid_sha256(&sha256) {
        let (sha, name, r) = (sha256.to_ascii_lowercase(), name_of(&p), result.clone());
        let _ = blocking(move || history::record(&sha, &name, Some(&r), None)).await;
    }
    Ok(result)
}

#[tauri::command]
pub async fn scan_key_status() -> bool {
    blocking(sys::key::saved).await.unwrap_or(false)
}

#[tauri::command]
pub async fn scan_key_save(key: String) -> Result<(), String> {
    let key = key.trim().to_string();
    if !vt::valid_key(&key) {
        return Err("This does not look like a VirusTotal key. Copy it again from your VirusTotal account.".into());
    }
    blocking(move || sys::key::save(&key)).await?
}

#[tauri::command]
pub async fn scan_key_remove() -> Result<(), String> {
    blocking(sys::key::remove).await?
}

async fn key() -> Result<String, String> {
    blocking(sys::key::read).await?.ok_or_else(no_key)
}

fn progress(app: &AppHandle) -> impl Fn(&str) + Send + Sync + use<> {
    let app = app.clone();
    move |msg: &str| {
        let _ = app.emit(PROGRESS, msg.to_string());
    }
}

async fn remember(sha256: String, name: String, report: &VtReport) {
    let stats = report.stats.clone();
    let _ = blocking(move || history::record(&sha256, &name, None, Some(&stats))).await;
}

/// What VirusTotal already knows about the hash. Only the hash leaves the PC. None: never seen.
#[tauri::command]
pub async fn scan_vt_lookup(app: AppHandle, sha256: String, name: String) -> Result<Option<VtReport>, String> {
    let key = key().await?;
    let report = client::lookup(&key, &sha256, &progress(&app)).await?;
    if let Some(r) = &report {
        remember(sha256.to_ascii_lowercase(), name, r).await;
    }
    Ok(report)
}

/// Sends the file itself to VirusTotal. The page only calls this after the user confirms.
#[tauri::command]
pub async fn scan_vt_upload(app: AppHandle, path: String, sha256: String) -> Result<VtReport, String> {
    let p = file_path(&path)?;
    if !vt::valid_sha256(&sha256) {
        return Err("Scan the file on this PC first.".into());
    }
    let key = key().await?;
    let report = client::upload(&key, &p, &sha256, &progress(&app)).await?;
    remember(sha256.to_ascii_lowercase(), name_of(&p), &report).await;
    Ok(report)
}

/// Stops waiting for an upload's analysis (VirusTotal keeps going).
#[tauri::command]
pub async fn scan_vt_cancel() {
    client::cancel();
}

#[tauri::command]
pub async fn scan_history() -> Vec<HistoryEntry> {
    blocking(history::load).await.unwrap_or_default()
}

#[tauri::command]
pub async fn scan_history_clear() {
    let _ = blocking(history::clear).await;
}

/// Opens VirusTotal in the browser: the page for the user's key, or a file's report. The address
/// is built here so the page cannot open anything else.
#[tauri::command]
pub async fn scan_open(target: String, sha256: Option<String>) -> Result<(), String> {
    let url = match (target.as_str(), sha256) {
        ("key", _) => "https://www.virustotal.com/gui/my-apikey".to_string(),
        ("report", Some(s)) if vt::valid_sha256(&s) => format!("{}{}", vt::GUI, s.to_ascii_lowercase()),
        _ => return Err("Akmē does not know this page.".into()),
    };
    sys::open_url(&url)
}
