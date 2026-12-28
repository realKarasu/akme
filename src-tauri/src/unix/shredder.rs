//! Stand-ins outside Windows, where the File Shredder page is hidden.

use std::path::Path;

const NOT_HERE: &str = "The File Shredder only exists on Windows.";

pub fn pick_files(_owner: Option<isize>) -> Result<Vec<String>, String> {
    Err(NOT_HERE.into())
}

pub fn count_streams(_path: &Path) -> u32 {
    0
}

pub fn prepare_and_wipe_streams(_path: &Path) -> u32 {
    0
}

pub fn validate_file(_path: &Path) -> Result<(), String> {
    Err(NOT_HERE.into())
}
