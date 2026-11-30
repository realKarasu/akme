//! Luna only changes the mouse pointer on Windows (the page only appears there).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorImage {
    pub size: u32,
    pub hot_x: u32,
    pub hot_y: u32,
    pub rgba: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorRole {
    pub role: String,
    pub images: Vec<CursorImage>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorStatus {
    pub applied: bool,
}

const NOT_HERE: &str = "Luna only changes the mouse pointer on Windows.";

pub fn status() -> CursorStatus {
    CursorStatus { applied: false }
}

pub fn apply(_roles: &[CursorRole], _size: u32) -> Result<CursorStatus, String> {
    Err(NOT_HERE.into())
}

pub fn reset() -> Result<CursorStatus, String> {
    Ok(status())
}
