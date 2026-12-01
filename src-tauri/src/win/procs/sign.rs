//! Who signed a file, as Windows checks it: the signature inside the file, else the catalogs
//! Windows keeps for its own files. No network: revocation is not checked online.
//! Results are kept per path, size and date, and checked on a worker thread for the live list.

use crate::taskman::Signature;
use std::collections::{HashMap, HashSet};
use std::os::windows::io::AsRawHandle;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Security::Cryptography::Catalog::{
    CryptCATAdminAcquireContext2, CryptCATAdminCalcHashFromFileHandle2, CryptCATAdminEnumCatalogFromHash,
    CryptCATAdminReleaseCatalogContext, CryptCATAdminReleaseContext, CryptCATCatalogInfoFromContext, CATALOG_INFO,
};
use windows::Win32::Security::Cryptography::{CertGetNameStringW, CERT_NAME_SIMPLE_DISPLAY_TYPE};
use windows::Win32::Security::WinTrust::{
    WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2,
    WINTRUST_CATALOG_INFO, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_CATALOG,
    WTD_CHOICE_FILE, WTD_REVOCATION_CHECK_NONE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};

type Key = (String, u64, u64);

static CACHE: OnceLock<Mutex<HashMap<Key, Signature>>> = OnceLock::new();
static QUEUED: OnceLock<Mutex<HashSet<Key>>> = OnceLock::new();
static WORKER: OnceLock<Mutex<Sender<Key>>> = OnceLock::new();

fn cache() -> &'static Mutex<HashMap<Key, Signature>> {
    CACHE.get_or_init(Default::default)
}

fn key_of(path: &str) -> Option<Key> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    Some((path.to_lowercase(), meta.len(), mtime))
}

/// The cached result, or None after asking the worker to check it.
pub fn cached_or_queue(path: &str) -> Option<Signature> {
    let Some(key) = key_of(path) else { return Some(Signature::Unknown) };
    if let Some(s) = cache().lock().ok()?.get(&key) {
        return Some(s.clone());
    }
    let queued = QUEUED.get_or_init(Default::default);
    if queued.lock().ok()?.insert(key.clone()) {
        let tx = WORKER.get_or_init(|| {
            let (tx, rx) = channel::<Key>();
            std::thread::Builder::new()
                .name("akme-sign".into())
                .spawn(move || {
                    let _com = super::Com::init();
                    for key in rx {
                        let sig = verify(&key.0);
                        if let Ok(mut c) = cache().lock() {
                            c.insert(key.clone(), sig);
                        }
                        if let Ok(mut q) = QUEUED.get_or_init(Default::default).lock() {
                            q.remove(&key);
                        }
                    }
                })
                .ok();
            Mutex::new(tx)
        });
        if let Ok(tx) = tx.lock() {
            let _ = tx.send(key);
        }
    }
    None
}

/// Checks now (or from the cache), for lists read once.
pub fn checked(path: &str) -> Signature {
    let Some(key) = key_of(path) else { return Signature::Unknown };
    if let Some(s) = cache().lock().ok().and_then(|c| c.get(&key).cloned()) {
        return s;
    }
    let sig = verify(path);
    if let Ok(mut c) = cache().lock() {
        c.insert(key, sig.clone());
    }
    sig
}

const TRUST_E_NOSIGNATURE: u32 = 0x800B_0100;
const TRUST_E_SUBJECT_FORM_UNKNOWN: u32 = 0x800B_0003;
const TRUST_E_PROVIDER_UNKNOWN: u32 = 0x800B_0001;

/// What a failed check means, in plain words. None when it says nothing about the file.
fn failure(code: u32) -> Option<&'static str> {
    Some(match code {
        0x8009_6010 => "the file was changed after it was signed.",
        0x800B_010C => "its certificate was revoked.",
        0x800B_0111 => "its certificate is marked as not trusted on this PC.",
        0x800B_0109 => "its certificate does not lead to a trusted authority.",
        0x800B_0101 => "its certificate had expired when it was signed.",
        0x800B_010A => "its certificate chain is incomplete.",
        0x8009_6004 | 0x8009_6005 => "the signature is damaged.",
        _ => return None,
    })
}

/// Checks a file's signature now.
pub fn verify(path: &str) -> Signature {
    let Ok(file) = std::fs::File::open(path) else { return Signature::Unknown };
    let handle = HANDLE(file.as_raw_handle());
    let wide = HSTRING::from(path);
    let (code, signer) = unsafe { embedded(&wide, handle) };
    let code = code as u32;
    if code == 0 {
        return Signature::Valid { signer: signer.unwrap_or_else(|| "an unnamed publisher".into()) };
    }
    if matches!(code, TRUST_E_NOSIGNATURE | TRUST_E_SUBJECT_FORM_UNKNOWN | TRUST_E_PROVIDER_UNKNOWN) {
        return match unsafe { catalog(&wide, handle) } {
            Some((0, signer)) => Signature::Valid { signer: signer.unwrap_or_else(|| "Microsoft Windows".into()) },
            Some((c, _)) => match failure(c as u32) {
                Some(why) => Signature::Invalid { why: why.into() },
                None => Signature::Unknown,
            },
            None => Signature::Unsigned,
        };
    }
    match failure(code) {
        Some(why) => Signature::Invalid { why: why.into() },
        None => Signature::Unknown,
    }
}

unsafe fn run(data: &mut WINTRUST_DATA) -> (i32, Option<String>) {
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    data.dwStateAction = WTD_STATEACTION_VERIFY;
    let code = WinVerifyTrust(HWND::default(), &mut action, data as *mut _ as *mut _);
    let mut signer = None;
    if code == 0 {
        let prov = WTHelperProvDataFromStateData(data.hWVTStateData);
        if !prov.is_null() {
            let sgnr = WTHelperGetProvSignerFromChain(prov, 0, false, 0);
            if !sgnr.is_null() && (*sgnr).csCertChain > 0 && !(*sgnr).pasCertChain.is_null() {
                let cert = (*(*sgnr).pasCertChain).pCert;
                if !cert.is_null() {
                    let mut buf = [0u16; 256];
                    let n = CertGetNameStringW(cert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut buf)) as usize;
                    if n > 1 {
                        signer = Some(String::from_utf16_lossy(&buf[..n - 1]));
                    }
                }
            }
        }
    }
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    let _ = WinVerifyTrust(HWND::default(), &mut action, data as *mut _ as *mut _);
    (code, signer)
}

fn base() -> WINTRUST_DATA {
    WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwProvFlags: WTD_REVOCATION_CHECK_NONE | WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    }
}

unsafe fn embedded(path: &HSTRING, handle: HANDLE) -> (i32, Option<String>) {
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(path.as_ptr()),
        hFile: handle,
        ..Default::default()
    };
    let mut data = WINTRUST_DATA { dwUnionChoice: WTD_CHOICE_FILE, Anonymous: WINTRUST_DATA_0 { pFile: &mut file }, ..base() };
    run(&mut data)
}

/// Windows' own files are signed through catalogs. None when no catalog lists the file.
unsafe fn catalog(path: &HSTRING, handle: HANDLE) -> Option<(i32, Option<String>)> {
    for algo in [w!("SHA256"), w!("SHA1")] {
        let mut admin = 0isize;
        if CryptCATAdminAcquireContext2(&mut admin, None, algo, None, None).is_err() {
            continue;
        }
        let found = (|| {
            let mut size = 0u32;
            let _ = CryptCATAdminCalcHashFromFileHandle2(admin, handle, &mut size, None, None);
            if size == 0 || size > 256 {
                return None;
            }
            let mut hash = vec![0u8; size as usize];
            CryptCATAdminCalcHashFromFileHandle2(admin, handle, &mut size, Some(hash.as_mut_ptr()), None).ok()?;
            let cat = CryptCATAdminEnumCatalogFromHash(admin, &hash, None, None);
            if cat == 0 {
                return None;
            }
            let mut info = CATALOG_INFO { cbStruct: std::mem::size_of::<CATALOG_INFO>() as u32, ..Default::default() };
            let result = if CryptCATCatalogInfoFromContext(cat, &mut info, 0).is_ok() {
                let tag: Vec<u16> = hash.iter().map(|b| format!("{b:02X}")).collect::<String>().encode_utf16().chain([0]).collect();
                let mut ci = WINTRUST_CATALOG_INFO {
                    cbStruct: std::mem::size_of::<WINTRUST_CATALOG_INFO>() as u32,
                    pcwszCatalogFilePath: PCWSTR(info.wszCatalogFile.as_ptr()),
                    pcwszMemberTag: PCWSTR(tag.as_ptr()),
                    pcwszMemberFilePath: PCWSTR(path.as_ptr()),
                    hMemberFile: handle,
                    pbCalculatedFileHash: hash.as_mut_ptr(),
                    cbCalculatedFileHash: size,
                    hCatAdmin: admin,
                    ..Default::default()
                };
                let mut data =
                    WINTRUST_DATA { dwUnionChoice: WTD_CHOICE_CATALOG, Anonymous: WINTRUST_DATA_0 { pCatalog: &mut ci }, ..base() };
                Some(run(&mut data))
            } else {
                None
            };
            let _ = CryptCATAdminReleaseCatalogContext(admin, cat, 0);
            result
        })();
        let _ = CryptCATAdminReleaseContext(admin, 0);
        if found.is_some() {
            return found;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read only: checks files that ship with Windows. Run with --ignored.
    #[test]
    #[ignore]
    fn checks_windows_files() {
        let root = std::env::var("SystemRoot").unwrap();
        let notepad = verify(&format!(r"{root}\System32\notepad.exe"));
        println!("notepad: {notepad:?}");
        assert!(matches!(notepad, Signature::Valid { .. }));
        let svchost = verify(&format!(r"{root}\System32\svchost.exe"));
        println!("svchost: {svchost:?}");
        assert!(matches!(svchost, Signature::Valid { .. }));
        let plain = std::env::temp_dir().join("akme-sign-test.txt");
        std::fs::write(&plain, "not signed").unwrap();
        let sig = verify(&plain.to_string_lossy());
        let _ = std::fs::remove_file(&plain);
        println!("plain file: {sig:?}");
        assert!(matches!(sig, Signature::Unsigned));
    }
}
