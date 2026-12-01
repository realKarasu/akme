//! The user's VirusTotal key, kept in Windows Credential Manager (never in settings.json).
//! Only `saved` reaches the page; the key itself stays in Rust.

use crate::win::credential;

const TARGET: &str = "Akme/VirusTotal";

/// The saved key, if there is one.
pub fn read() -> Option<String> {
    credential::read(TARGET)
}

pub fn saved() -> bool {
    read().is_some()
}

pub fn save(key: &str) -> Result<(), String> {
    credential::write(TARGET, key)
}

pub fn remove() -> Result<(), String> {
    credential::delete(TARGET);
    if saved() {
        return Err("Windows did not remove the key from Credential Manager.".into());
    }
    Ok(())
}
