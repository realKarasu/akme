//! The Disk space page only appears on Windows and macOS. Folders are still listed with `std::fs` so the
//! shared code builds and its tests run here; drives, the picker and the Recycle Bin are not.

use crate::diskmap::{Drive, Entry};
use std::io;
use std::path::Path;

const NOT_HERE: &str = "The Disk space page only exists on Windows and macOS.";

pub fn list_dir(path: &Path) -> io::Result<Vec<Entry>> {
    crate::diskmap::std_list(path)
}

pub fn drives() -> Vec<Drive> {
    Vec::new()
}

pub fn pick_folder(_owner: Option<isize>) -> Result<Option<String>, String> {
    Err(NOT_HERE.into())
}

pub fn recycle(_path: &Path) -> Result<(), String> {
    Err(NOT_HERE.into())
}

pub fn reveal(_path: &Path) -> Result<(), String> {
    Err(NOT_HERE.into())
}

pub fn admin() -> bool {
    false
}
