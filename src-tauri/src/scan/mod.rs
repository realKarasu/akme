//! The Virus scan page: what Akmē can tell about one file.
//!
//! Step 1 stays on the PC: hashes, file type, PE details and a Microsoft Defender scan of the file.
//! Step 2 asks VirusTotal about the hash with the user's own key, and uploads the file only when the
//! user presses the button for it. The parsing here is plain Rust with tests; what talks to Windows
//! (Defender, signatures, the key in Credential Manager, the open dialog) lives in `plat::scan`.

// Outside Windows the page does not exist, so most of this is never called there.
#![cfg_attr(not(windows), allow(dead_code))]

pub mod client;
pub mod commands;
pub mod defender;
pub mod facts;
pub mod history;
pub mod pe;
pub mod vt;

#[cfg(not(windows))]
use crate::unix::scan as sys;
#[cfg(windows)]
use crate::win::scan as sys;
use serde::{Deserialize, Serialize};

/// What Windows says about the file's digital signature.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Signature {
    /// "valid", "none" or "invalid".
    pub status: String,
    /// The name on the certificate that signed it.
    pub signer: Option<String>,
    /// Signed through a Windows catalog rather than inside the file (most Windows files).
    pub catalog: bool,
    /// Why an invalid signature is invalid.
    pub note: Option<String>,
}

/// Everything Step 1 learns without the Defender scan.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileReport {
    pub path: String,
    pub name: String,
    pub size: u64,
    /// What the first bytes say the file is.
    pub kind: String,
    pub md5: String,
    pub sha1: String,
    pub sha256: String,
    /// Shannon entropy of the whole file, 0 to 8 bits per byte.
    pub entropy: f64,
    pub pe: Option<pe::PeInfo>,
    pub signature: Option<Signature>,
}
