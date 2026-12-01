//! A secret kept in Windows Credential Manager (generic credential, this user, this computer).
//! Windows encrypts it with the user's sign-in; it never goes into Akmē's settings files.

use windows::core::{HSTRING, PWSTR};
use windows::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
};

pub fn write(target: &str, secret: &str) -> Result<(), String> {
    let name = HSTRING::from(target);
    let user = HSTRING::from("Akme");
    let mut blob = secret.as_bytes().to_vec();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(name.as_ptr() as *mut u16),
        UserName: PWSTR(user.as_ptr() as *mut u16),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    let done = unsafe { CredWriteW(&cred, 0) };
    blob.fill(0);
    done.map_err(|_| "Windows could not save the token in Credential Manager.".into())
}

pub fn read(target: &str) -> Option<String> {
    let mut p: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe { CredReadW(&HSTRING::from(target), CRED_TYPE_GENERIC, None, &mut p) }.ok()?;
    if p.is_null() {
        return None;
    }
    let out = unsafe {
        let c = &*p;
        let bytes =
            if c.CredentialBlob.is_null() { &[][..] } else { std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize) };
        let s = String::from_utf8(bytes.to_vec()).ok();
        CredFree(p as *const core::ffi::c_void);
        s
    };
    out.filter(|s| !s.is_empty())
}

pub fn delete(target: &str) {
    let _ = unsafe { CredDeleteW(&HSTRING::from(target), CRED_TYPE_GENERIC, None) };
}
