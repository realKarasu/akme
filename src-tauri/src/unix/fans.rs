//! The fans page only appears on Windows.

use crate::settings::FanSettings;
use std::path::PathBuf;

const ONLY_WINDOWS: &str = "Only Akmē on Windows shows the fans page.";

pub type FansStatus = ();

pub fn status(_modules: Option<PathBuf>, _settings: FanSettings) -> Result<FansStatus, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn apply(_modules: Option<PathBuf>, _settings: FanSettings) -> Result<FansStatus, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn calibrate(_id: &str) -> Result<(), String> {
    Err(ONLY_WINDOWS.into())
}

pub fn unwatch() {}

pub fn restore_all() {}

pub fn restore_after_panic() {}

pub fn apply_at_startup(_modules: Option<PathBuf>, _settings: FanSettings) {}
