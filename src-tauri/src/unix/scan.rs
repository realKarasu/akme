//! The Virus scan page only exists on Windows: these stand-ins say so.

use crate::scan::defender::DefenderResult;
use crate::scan::Signature;
use std::path::Path;

const NOT_HERE: &str = "The virus scan only works in Akmē on Windows.";

pub mod key {
    use super::NOT_HERE;

    pub fn read() -> Option<String> {
        None
    }

    pub fn saved() -> bool {
        false
    }

    pub fn save(_key: &str) -> Result<(), String> {
        Err(NOT_HERE.into())
    }

    pub fn remove() -> Result<(), String> {
        Err(NOT_HERE.into())
    }
}

pub mod trust {
    use super::{Path, Signature};

    pub fn signature(_path: &Path, _size: u64) -> Signature {
        Signature { status: "none".into(), ..Default::default() }
    }
}

pub mod dialog {
    use super::NOT_HERE;

    pub fn pick(_owner: Option<isize>) -> Result<Option<String>, String> {
        Err(NOT_HERE.into())
    }
}

pub fn defender_scan(_path: &Path) -> DefenderResult {
    DefenderResult::new("missing", Some(NOT_HERE.into()))
}

pub fn open_url(_url: &str) -> Result<(), String> {
    Err(NOT_HERE.into())
}
