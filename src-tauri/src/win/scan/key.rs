//! The user's VirusTotal key, kept in Windows Credential Manager (never in settings.json).
//! Only `saved` reaches the page; the key itself stays in Rust.

use windows::core::{HSTRING, PWSTR};
use windows::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
};

const TARGET: &str = "Akme/VirusTotal";

/// The saved key, if there is one.
pub fn read() -> Option<String> {
    let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe { CredReadW(&HSTRING::from(TARGET), CRED_TYPE_GENERIC, None, &mut cred) }.ok()?;
    if cred.is_null() {
        return None;
    }
    let key = unsafe {
        let c = &*cred;
        let blob =
            if c.CredentialBlob.is_null() { &[][..] } else { std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize) };
        String::from_utf8(blob.to_vec()).ok()
    };
    unsafe { CredFree(cred as *const _) };
    key.filter(|k| !k.is_empty())
}

pub fn saved() -> bool {
    read().is_some()
}

pub fn save(key: &str) -> Result<(), String> {
    let target = HSTRING::from(TARGET);
    let user = HSTRING::from("Akme");
    let mut blob = key.as_bytes().to_vec();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_ptr() as *mut u16),
        UserName: PWSTR(user.as_ptr() as *mut u16),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    let done = unsafe { CredWriteW(&cred, 0) };
    // Wipe our copy of the key once Windows has its own.
    blob.iter_mut().for_each(|b| *b = 0);
    done.map_err(|_| "Windows did not save the key in Credential Manager.".to_string())
}

pub fn remove() -> Result<(), String> {
    match unsafe { CredDeleteW(&HSTRING::from(TARGET), CRED_TYPE_GENERIC, None) } {
        Ok(()) => Ok(()),
        // ERROR_NOT_FOUND: nothing was saved.
        Err(e) if e.code().0 as u32 == 0x8007_0490 => Ok(()),
        Err(_) => Err("Windows did not remove the key from Credential Manager.".into()),
    }
}
