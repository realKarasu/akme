//! The checkup reads Windows only (the page only appears there).

use crate::checkup::{CheckupProgress, CheckupReport};

const NOT_HERE: &str = "The checkup only exists on Windows.";

pub fn run(_progress: impl Fn(CheckupProgress)) -> Result<CheckupReport, String> {
    Err(NOT_HERE.into())
}
