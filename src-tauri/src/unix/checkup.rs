//! The checkup reads Windows only (the page only appears there).

use crate::checkup::{CheckupProgress, CheckupReport};

const NOT_HERE: &str = "The checkup only exists on Windows.";

pub fn run(_progress: impl Fn(CheckupProgress)) -> Result<CheckupReport, String> {
    Err(NOT_HERE.into())
}

pub mod perf {
    use crate::checkup::perf::{PerfMode, PerfReport};
    use crate::checkup::CheckupProgress;

    pub fn run(_mode: PerfMode, _modules: Option<std::path::PathBuf>, _progress: impl Fn(CheckupProgress) + Sync) -> Result<PerfReport, String> {
        Err(super::NOT_HERE.into())
    }

    pub fn cancel() {}
}
