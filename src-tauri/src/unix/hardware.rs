//! The hardware page only appears on Windows.

const ONLY_WINDOWS: &str = "Only Akmē on Windows shows the hardware page.";

pub type HardwareReport = ();
pub type LiveReading = ();

pub fn report() -> Result<HardwareReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn live(_modules: Option<std::path::PathBuf>) -> Result<LiveReading, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn stop() {}

pub fn pawnio_installed() -> bool {
    false
}

pub fn install_pawnio(_modules: Option<std::path::PathBuf>) -> Result<(), String> {
    Err(ONLY_WINDOWS.into())
}
