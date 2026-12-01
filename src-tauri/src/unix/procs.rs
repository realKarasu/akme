//! The Processes page reads Windows processes only (the page only appears there).

use crate::taskman::{ProcessSnapshot, StartupEntry};

const NOT_HERE: &str = "The process list only exists on Windows.";

pub fn snapshot() -> ProcessSnapshot {
    ProcessSnapshot::default()
}

pub fn end(_key: &str, _pids: &[u32]) -> Result<u32, String> {
    Err(NOT_HERE.into())
}

pub fn reveal(_path: &str) -> Result<(), String> {
    Err(NOT_HERE.into())
}

pub fn startup_list() -> Vec<StartupEntry> {
    Vec::new()
}
