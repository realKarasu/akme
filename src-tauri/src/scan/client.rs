//! Talking to VirusTotal with the user's key: hash lookups, uploads on request, and waiting for
//! the analysis. A free key allows 4 requests a minute, so every request waits for a free slot.
//! The key travels only in the x-apikey header and is never logged or returned.

use super::vt::{self, VtReport};
use reqwest::multipart::{Form, Part};
use reqwest::{Client, RequestBuilder};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const API: &str = "https://www.virustotal.com/api/v3";
/// Bigger files go through a one-time upload address.
pub const DIRECT_LIMIT: u64 = 32 << 20;
pub const UPLOAD_LIMIT: u64 = 650 << 20;
const PER_MINUTE: usize = 4;
const MINUTE_MS: u64 = 60_000;
const POLL_EVERY: Duration = Duration::from_secs(20);
const POLL_FOR: Duration = Duration::from_secs(30 * 60);

static STAMPS: Mutex<VecDeque<u64>> = Mutex::new(VecDeque::new());
static CANCEL: AtomicBool = AtomicBool::new(false);

/// Says what is going on while a request waits or an analysis runs.
pub type Progress<'a> = &'a (dyn Fn(&str) + Send + Sync);

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// How long to wait before the next request, given when the recent ones went out.
pub fn wait_ms(stamps: &[u64], now: u64) -> u64 {
    let recent: Vec<u64> = stamps.iter().copied().filter(|&t| t + MINUTE_MS > now).collect();
    if recent.len() < PER_MINUTE {
        return 0;
    }
    (recent[recent.len() - PER_MINUTE] + MINUTE_MS).saturating_sub(now)
}

/// Waits until the key may send another request, then counts this one.
async fn slot(progress: Progress<'_>) {
    loop {
        let wait = {
            let mut stamps = STAMPS.lock().unwrap_or_else(|e| e.into_inner());
            let now = now_ms();
            while stamps.front().is_some_and(|&t| t + MINUTE_MS <= now) {
                stamps.pop_front();
            }
            let wait = wait_ms(stamps.make_contiguous(), now);
            if wait == 0 {
                stamps.push_back(now);
                return;
            }
            wait
        };
        progress(&format!("Waiting {} s: a free VirusTotal key allows 4 requests a minute.", wait.div_ceil(1000)));
        tokio::time::sleep(Duration::from_millis(wait.min(5_000))).await;
    }
}

fn client() -> Result<&'static Client, String> {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    if let Some(c) = CLIENT.get() {
        return Ok(c);
    }
    // reqwest is built without a TLS provider of its own: use ring, like the updater.
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    let built = Client::builder()
        .user_agent("Akme")
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|_| "Akmē could not prepare a secure connection.".to_string())?;
    Ok(CLIENT.get_or_init(|| built))
}

fn net_error(e: reqwest::Error) -> String {
    // reqwest's own text carries the address; keep it out of the page and the logs.
    if e.is_timeout() {
        "VirusTotal took too long to answer. Try again.".into()
    } else if e.is_connect() {
        "Akmē could not reach VirusTotal. Check the internet connection.".into()
    } else {
        "The connection to VirusTotal broke off. Try again.".into()
    }
}

/// Sends a request built by `build`; after a 429 it waits a minute and tries once more.
async fn call(key: &str, progress: Progress<'_>, build: impl Fn(&Client) -> RequestBuilder) -> Result<(u16, String), String> {
    let c = client()?;
    for attempt in 0..2 {
        slot(progress).await;
        let resp = build(c).header("x-apikey", key).send().await.map_err(net_error)?;
        let status = resp.status().as_u16();
        let body = resp.text().await.map_err(net_error)?;
        if status == 429 && attempt == 0 {
            progress("VirusTotal asked Akmē to slow down. Trying again in a minute.");
            tokio::time::sleep(Duration::from_secs(60)).await;
            continue;
        }
        return Ok((status, body));
    }
    Err(vt::error_text(429, ""))
}

/// The report VirusTotal has for this hash, or None when it never saw the file.
pub async fn lookup(key: &str, sha256: &str, progress: Progress<'_>) -> Result<Option<VtReport>, String> {
    if !vt::valid_sha256(sha256) {
        return Err("This is not a SHA-256 hash.".into());
    }
    progress("Asking VirusTotal about this hash...");
    let url = format!("{API}/files/{}", sha256.to_ascii_lowercase());
    match call(key, progress, |c| c.get(&url)).await? {
        (200, body) => vt::parse_file(&body).map(Some),
        (404, _) => Ok(None),
        (status, body) => Err(vt::error_text(status, &body)),
    }
}

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

fn stopped() -> String {
    "Stopped waiting. VirusTotal keeps analysing the file: look it up again in a few minutes.".into()
}

/// Sends the file to VirusTotal, waits for the analysis, and returns the report.
pub async fn upload(key: &str, path: &Path, sha256: &str, progress: Progress<'_>) -> Result<VtReport, String> {
    CANCEL.store(false, Ordering::SeqCst);
    let size = std::fs::metadata(path).map_err(|e| format!("Akmē cannot open this file: {e}"))?.len();
    if size > UPLOAD_LIMIT {
        return Err("VirusTotal takes files up to 650 MB.".into());
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    let target = if size > DIRECT_LIMIT {
        progress("Asking VirusTotal for an upload address for a big file...");
        match call(key, progress, |c| c.get(format!("{API}/files/upload_url"))).await? {
            (200, body) => vt::parse_upload_url(&body)?,
            (status, body) => return Err(vt::error_text(status, &body)),
        }
    } else {
        format!("{API}/files")
    };

    progress(&format!("Uploading {name} to VirusTotal..."));
    let c = client()?;
    let mut id = None;
    for attempt in 0..2 {
        slot(progress).await;
        let file = tokio::fs::File::open(path).await.map_err(|e| format!("Akmē cannot read this file: {e}"))?;
        let form = Form::new().part("file", Part::stream_with_length(file, size).file_name(name.clone()));
        let resp = c.post(&target).header("x-apikey", key).multipart(form).send().await.map_err(net_error)?;
        let status = resp.status().as_u16();
        let body = resp.text().await.map_err(net_error)?;
        match status {
            200 => {
                id = Some(vt::parse_upload(&body)?);
                break;
            }
            429 if attempt == 0 => {
                progress("VirusTotal asked Akmē to slow down. Trying again in a minute.");
                tokio::time::sleep(Duration::from_secs(60)).await;
            }
            _ => return Err(vt::error_text(status, &body)),
        }
    }
    let id = id.ok_or_else(|| vt::error_text(429, ""))?;

    let started = std::time::Instant::now();
    let url = format!("{API}/analyses/{id}");
    loop {
        // Wait between checks, a second at a time so Stop answers quickly.
        for _ in 0..POLL_EVERY.as_secs() {
            if CANCEL.load(Ordering::SeqCst) {
                return Err(stopped());
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        if started.elapsed() > POLL_FOR {
            return Err("VirusTotal has not finished after 30 minutes. Look the file up again later.".into());
        }
        let (status, body) = call(key, progress, |c| c.get(&url)).await?;
        if status != 200 {
            return Err(vt::error_text(status, &body));
        }
        let (state, _) = vt::parse_analysis(&body)?;
        if state == "completed" {
            break;
        }
        let what = if state == "queued" { "waiting in VirusTotal's queue" } else { "being analysed" };
        progress(&format!("The file is {what} ({} s so far).", started.elapsed().as_secs()));
    }
    if CANCEL.load(Ordering::SeqCst) {
        return Err(stopped());
    }
    lookup(key, sha256, progress)
        .await?
        .ok_or_else(|| "VirusTotal finished but has no report yet. Look the file up again in a minute.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limit_window() {
        assert_eq!(wait_ms(&[], 100_000), 0);
        assert_eq!(wait_ms(&[90_000, 95_000, 99_000], 100_000), 0);
        // Four in the last minute: the next one waits until the oldest of them is a minute old.
        assert_eq!(wait_ms(&[50_000, 90_000, 95_000, 99_000], 100_000), 10_000);
        // Old stamps do not count.
        assert_eq!(wait_ms(&[1_000, 2_000, 95_000, 99_000], 100_000), 0);
        assert_eq!(wait_ms(&[41_000, 42_000, 43_000, 44_000, 45_000], 100_000), 2_000);
    }
}
