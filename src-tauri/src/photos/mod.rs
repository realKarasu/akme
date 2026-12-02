//! Product photos for the hardware page. A photo is looked up online once per part, by its
//! model name only, then kept in the app data folder: later runs make no network call.

pub mod name;
mod web;

use base64::Engine as _;
use name::{tokens, Ask};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// A search that found nothing is tried again after this long.
const RETRY_SECS: u64 = 14 * 24 * 3600;

/// What the page shows for one part.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    /// The normalised name, also the id a hidden photo is remembered by.
    pub key: String,
    /// The image as a data address, or None when there is no photo.
    pub data_url: Option<String>,
    /// The site the photo comes from.
    pub source: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Entry {
    /// The image file in the photos folder. None: nothing fitting was found.
    file: Option<String>,
    page: Option<String>,
    at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Index {
    version: u32,
    entries: HashMap<String, Entry>,
}

static INDEX_LOCK: Mutex<()> = Mutex::new(());

fn folder() -> PathBuf {
    crate::settings::data_dir().join("photos")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn load(dir: &Path) -> Index {
    std::fs::read(dir.join("index.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// The key for a part, also when its name is too vague to search.
pub fn key_of(ask: &Ask) -> String {
    match name::target(ask) {
        Some(t) => t.cache_key(),
        None => format!("{}:{}", ask.kind.id(), tokens(&ask.model).join(" ")),
    }
}

fn file_name(key: &str, mime: &str) -> String {
    let hash = Sha256::digest(key.as_bytes());
    let hex: String = hash.iter().take(12).map(|b| format!("{b:02x}")).collect();
    let ext = match mime {
        "image/png" => "png",
        "image/webp" => "webp",
        _ => "jpg",
    };
    format!("{hex}.{ext}")
}

fn site(page: Option<&str>) -> Option<String> {
    let host = reqwest::Url::parse(page?).ok()?.host_str()?.to_ascii_lowercase();
    Some(host.trim_start_matches("www.").to_string())
}

/// The kept photo, read again and checked like a fresh download.
fn from_disk(dir: &Path, key: &str, e: &Entry) -> Option<Photo> {
    let file = e.file.as_deref()?;
    // Only a plain file name from our own index, never a path.
    if file.contains(['/', '\\']) || file.contains("..") {
        return None;
    }
    let bytes = std::fs::read(dir.join(file)).ok()?;
    let mime = web::sniff(&bytes)?;
    Some(Photo { key: key.to_string(), data_url: Some(data_url(mime, &bytes)), source: site(e.page.as_deref()) })
}

fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

enum Cached {
    Hit(Photo),
    /// Searched recently and nothing fitted.
    Nothing,
    Miss,
}

fn cached(dir: &Path, key: &str) -> Cached {
    let _guard = INDEX_LOCK.lock();
    let index = load(dir);
    let Some(e) = index.entries.get(key) else { return Cached::Miss };
    match e.file {
        Some(_) => from_disk(dir, key, e).map_or(Cached::Miss, Cached::Hit),
        None if now().saturating_sub(e.at) < RETRY_SECS => Cached::Nothing,
        None => Cached::Miss,
    }
}

fn remember(dir: &Path, key: &str, found: Option<&web::Found>) -> std::io::Result<()> {
    let _guard = INDEX_LOCK.lock();
    std::fs::create_dir_all(dir)?;
    let mut entry = Entry { file: None, page: None, at: now() };
    if let Some(f) = found {
        let file = file_name(key, f.mime);
        let tmp = dir.join(format!("{file}.tmp"));
        std::fs::write(&tmp, &f.bytes)?;
        std::fs::rename(&tmp, dir.join(&file))?;
        entry.file = Some(file);
        entry.page = f.page.clone();
    }
    let mut index = load(dir);
    index.version = 1;
    index.entries.insert(key.to_string(), entry);
    crate::settings::write_json_atomic(&dir.join("index.json"), &index)
}

/// The photo of one part: from the folder when kept, otherwise looked up online once.
pub async fn photo(ask: Ask) -> Result<Photo, String> {
    let key = key_of(&ask);
    let none = |key: String| Photo { key, data_url: None, source: None };
    let Some(target) = name::target(&ask) else { return Ok(none(key)) };
    let dir = folder();
    match cached(&dir, &key) {
        Cached::Hit(p) => return Ok(p),
        Cached::Nothing => return Ok(none(key)),
        Cached::Miss => {}
    }
    // Offline or blocked: nothing is remembered, the next visit tries again.
    let found = web::find(&target).await?;
    // A full disk only costs the cache: the photo still shows this time.
    let _ = remember(&dir, &key, found.as_ref());
    Ok(match found {
        Some(f) => Photo { key, data_url: Some(data_url(f.mime, &f.bytes)), source: site(f.page.as_deref()) },
        None => none(key),
    })
}

/// Deletes every kept photo, so the next visit looks them up again.
pub fn forget_all() -> Result<(), String> {
    let _guard = INDEX_LOCK.lock();
    match std::fs::remove_dir_all(folder()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("Akmē could not delete the saved photos.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::name::Kind;
    use super::*;

    fn ask(kind: Kind, maker: Option<&str>, model: &str) -> Ask {
        Ask { kind, maker: maker.map(String::from), model: model.into() }
    }

    #[test]
    fn keys_are_stable() {
        assert_eq!(key_of(&ask(Kind::Board, Some("Gigabyte Technology Co., Ltd."), "B550 GAMING X V2")), "board:gigabyte b550 gaming x v2");
        assert_eq!(key_of(&ask(Kind::Gpu, None, "AMD Radeon(TM) Graphics")), "gpu:amd radeon graphics");
        let f = file_name("board:gigabyte b550 gaming x v2", "image/png");
        assert!(f.ends_with(".png") && f.len() == 28);
    }

    #[test]
    fn cache_round_trip() {
        let dir = std::env::temp_dir().join(format!("akme-photos-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&[0, 0, 1, 0, 0, 0, 1, 0]);
        png.resize(4096, 0);
        let found = web::Found { bytes: png, mime: "image/png", page: Some("https://www.ldlc.com/en/product/x.html".into()) };
        assert!(matches!(cached(&dir, "gpu:x 1"), Cached::Miss));
        remember(&dir, "gpu:x 1", Some(&found)).unwrap();
        remember(&dir, "gpu:y 2", None).unwrap();
        match cached(&dir, "gpu:x 1") {
            Cached::Hit(p) => {
                assert!(p.data_url.unwrap().starts_with("data:image/png;base64,iVBORw0KGgo"));
                assert_eq!(p.source.as_deref(), Some("ldlc.com"));
            }
            _ => panic!("the photo was not kept"),
        }
        assert!(matches!(cached(&dir, "gpu:y 2"), Cached::Nothing));
        // A file that is not an image anymore is not served.
        let index = load(&dir);
        std::fs::write(dir.join(index.entries["gpu:x 1"].file.as_ref().unwrap()), b"<html>").unwrap();
        assert!(matches!(cached(&dir, "gpu:x 1"), Cached::Miss));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The real check: `cargo test --lib photos::tests::looks_up_real_parts -- --ignored --nocapture`.
    /// It goes online and saves nothing.
    #[test]
    #[ignore]
    fn looks_up_real_parts() {
        for a in [
            ask(Kind::Board, Some("Gigabyte Technology Co., Ltd."), "B550 GAMING X V2"),
            ask(Kind::Gpu, None, "NVIDIA GeForce RTX 5060"),
            ask(Kind::Cpu, None, "AMD Ryzen 7 5700X 8-Core Processor"),
            ask(Kind::Gpu, None, "AMD Radeon RX 7900 XTX"),
        ] {
            let t = name::target(&a).unwrap();
            let got = tauri::async_runtime::block_on(web::find(&t));
            match got {
                Ok(Some(f)) => {
                    println!("{} -> {} ({} bytes, {:?})", t.query(), f.page.unwrap_or_default(), f.bytes.len(), web::dimensions(&f.bytes))
                }
                Ok(None) => println!("{} -> nothing", t.query()),
                Err(e) => println!("{} -> error {e}", t.query()),
            }
        }
    }
}
