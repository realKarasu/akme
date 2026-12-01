//! Who signed a file, as Windows sees it (WinVerifyTrust). Checks stay on the PC: no revocation
//! lookups and no downloads, only what Windows already has in its caches and catalogs.

use crate::scan::Signature;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Security::Cryptography::Catalog::{
    CryptCATAdminAcquireContext2, CryptCATAdminCalcHashFromFileHandle2, CryptCATAdminEnumCatalogFromHash,
    CryptCATAdminReleaseCatalogContext, CryptCATAdminReleaseContext, CryptCATCatalogInfoFromContext, CATALOG_INFO,
};
use windows::Win32::Security::Cryptography::{CertGetNameStringW, BCRYPT_SHA256_ALGORITHM, CERT_NAME_SIMPLE_DISPLAY_TYPE};
use windows::Win32::Security::WinTrust::{
    WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2,
    WINTRUST_CATALOG_INFO, WINTRUST_DATA, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_CATALOG, WTD_CHOICE_FILE,
    WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};

const NO_SIGNATURE: u32 = 0x800B_0100;
const SUBJECT_FORM_UNKNOWN: u32 = 0x800B_0003;
const PROVIDER_UNKNOWN: u32 = 0x800B_0001;
/// Hashing a huge file for the catalog lookup takes long; such files are rarely catalog signed.
const CATALOG_LIMIT: u64 = 256 << 20;

/// What a WinVerifyTrust result means for the page.
pub fn status_of(code: u32) -> (&'static str, Option<&'static str>) {
    match code {
        0 => ("valid", None),
        NO_SIGNATURE | SUBJECT_FORM_UNKNOWN | PROVIDER_UNKNOWN => ("none", None),
        0x8009_6010 => ("invalid", Some("The file was changed after it was signed.")),
        0x800B_0109 => ("invalid", Some("The certificate chain ends in a root Windows does not trust.")),
        0x800B_0111 => ("invalid", Some("This signer is explicitly distrusted on this PC.")),
        0x800B_0101 => ("invalid", Some("The certificate expired and the signature has no time stamp.")),
        0x800B_010A => ("invalid", Some("Windows could not build the certificate chain.")),
        0x800B_010C => ("invalid", Some("The certificate was revoked.")),
        0x8009_2026 => ("invalid", Some("A policy on this PC blocks this signature.")),
        _ => ("invalid", Some("Windows does not accept this signature.")),
    }
}

/// Runs WinVerifyTrust with `data` set up by the caller, reads the signer, and closes the state.
fn verify(data: &mut WINTRUST_DATA) -> (u32, Option<String>) {
    let mut action: GUID = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    data.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
    data.dwUIChoice = WTD_UI_NONE;
    data.fdwRevocationChecks = WTD_REVOKE_NONE;
    data.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL;
    data.dwStateAction = WTD_STATEACTION_VERIFY;
    let code = unsafe { WinVerifyTrust(HWND::default(), &mut action, data as *mut _ as *mut _) } as u32;
    let mut signer = None;
    if !data.hWVTStateData.is_invalid() {
        unsafe {
            let prov = WTHelperProvDataFromStateData(data.hWVTStateData);
            if !prov.is_null() {
                let sgnr = WTHelperGetProvSignerFromChain(prov, 0, false, 0);
                if !sgnr.is_null() && (*sgnr).csCertChain > 0 && !(*sgnr).pasCertChain.is_null() {
                    let cert = (*(*sgnr).pasCertChain).pCert;
                    if !cert.is_null() {
                        let mut buf = [0u16; 256];
                        let n = CertGetNameStringW(cert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut buf)) as usize;
                        let name = String::from_utf16_lossy(&buf[..n.saturating_sub(1).min(buf.len())]);
                        signer = Some(name).filter(|n| !n.trim().is_empty());
                    }
                }
            }
        }
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        unsafe { WinVerifyTrust(HWND::default(), &mut action, data as *mut _ as *mut _) };
    }
    (code, signer)
}

fn embedded(path: &HSTRING) -> (u32, Option<String>) {
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(path.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA { dwUnionChoice: WTD_CHOICE_FILE, ..Default::default() };
    data.Anonymous.pFile = &mut file;
    verify(&mut data)
}

/// Looks for a Windows catalog that lists the file's hash (how most of Windows is signed).
fn catalog(path: &Path, wide: &HSTRING) -> Option<(u32, Option<String>)> {
    let file = std::fs::File::open(path).ok()?;
    let handle = HANDLE(file.as_raw_handle());
    // Newer catalogs use SHA-256 hashes, older ones SHA-1 (the default).
    for algorithm in [BCRYPT_SHA256_ALGORITHM, PCWSTR::null()] {
        let mut admin: isize = 0;
        if unsafe { CryptCATAdminAcquireContext2(&mut admin, None, algorithm, None, None) }.is_err() {
            continue;
        }
        let found = (|| {
            let mut size = 0u32;
            unsafe { CryptCATAdminCalcHashFromFileHandle2(admin, handle, &mut size, None, None) }.ok()?;
            let mut hash = vec![0u8; size as usize];
            unsafe { CryptCATAdminCalcHashFromFileHandle2(admin, handle, &mut size, Some(hash.as_mut_ptr()), None) }.ok()?;
            hash.truncate(size as usize);
            let info = unsafe { CryptCATAdminEnumCatalogFromHash(admin, &hash, None, None) };
            if info == 0 {
                return None;
            }
            let mut cat = CATALOG_INFO { cbStruct: std::mem::size_of::<CATALOG_INFO>() as u32, wszCatalogFile: [0; 260] };
            let ok = unsafe { CryptCATCatalogInfoFromContext(info, &mut cat, 0) }.is_ok();
            let result = ok.then(|| {
                let tag = HSTRING::from(hash.iter().map(|b| format!("{b:02X}")).collect::<String>());
                let mut ci = WINTRUST_CATALOG_INFO {
                    cbStruct: std::mem::size_of::<WINTRUST_CATALOG_INFO>() as u32,
                    pcwszCatalogFilePath: PCWSTR(cat.wszCatalogFile.as_ptr()),
                    pcwszMemberTag: PCWSTR(tag.as_ptr()),
                    pcwszMemberFilePath: PCWSTR(wide.as_ptr()),
                    hMemberFile: handle,
                    pbCalculatedFileHash: hash.as_mut_ptr(),
                    cbCalculatedFileHash: hash.len() as u32,
                    hCatAdmin: admin,
                    ..Default::default()
                };
                let mut data = WINTRUST_DATA { dwUnionChoice: WTD_CHOICE_CATALOG, ..Default::default() };
                data.Anonymous.pCatalog = &mut ci;
                verify(&mut data)
            });
            let _ = unsafe { CryptCATAdminReleaseCatalogContext(admin, info, 0) };
            result
        })();
        let _ = unsafe { CryptCATAdminReleaseContext(admin, 0) };
        if found.is_some() {
            return found;
        }
    }
    None
}

/// The file's signature: inside the file first, then in the Windows catalogs.
pub fn signature(path: &Path, size: u64) -> Signature {
    let wide = HSTRING::from(path.as_os_str());
    let (code, signer) = embedded(&wide);
    let (code, signer, from_catalog) = match status_of(code).0 {
        "none" if size <= CATALOG_LIMIT => match catalog(path, &wide) {
            Some((c, s)) => (c, s, true),
            None => (code, signer, false),
        },
        _ => (code, signer, false),
    };
    let (status, note) = status_of(code);
    Signature {
        status: status.into(),
        signer: if status == "none" { None } else { signer },
        catalog: from_catalog,
        note: note.map(String::from),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses() {
        assert_eq!(status_of(0).0, "valid");
        assert_eq!(status_of(NO_SIGNATURE).0, "none");
        assert_eq!(status_of(0x8009_6010), ("invalid", Some("The file was changed after it was signed.")));
        assert_eq!(status_of(0x1234).0, "invalid");
    }

    #[test]
    fn notepad_is_signed_by_microsoft() {
        let windir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
        let notepad = windir.join(r"System32\notepad.exe");
        if !notepad.is_file() {
            return;
        }
        let size = std::fs::metadata(&notepad).map(|m| m.len()).unwrap_or(0);
        let sig = signature(&notepad, size);
        assert_eq!(sig.status, "valid", "{sig:?}");
        assert!(sig.signer.unwrap_or_default().contains("Microsoft"));
    }
}
