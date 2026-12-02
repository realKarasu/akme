//! The Uninstaller reads Windows only (the page only appears there).

use crate::uninstall::{ProgramList, RemoveResult, UninstallOutcome, UninstallProgress};

const NOT_HERE: &str = "The Uninstaller only exists on Windows.";

pub fn list() -> ProgramList {
    ProgramList { store_error: Some(NOT_HERE.into()), ..Default::default() }
}

pub fn run(
    _id: &str,
    _restore_point: bool,
    _quiet: bool,
    _force: bool,
    _progress: impl Fn(UninstallProgress),
) -> Result<UninstallOutcome, String> {
    Err(NOT_HERE.into())
}

pub fn remove(_ids: &[String]) -> RemoveResult {
    RemoveResult { errors: vec![NOT_HERE.into()], ..Default::default() }
}
