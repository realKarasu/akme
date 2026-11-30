//! The Debloat page changes Windows only. Elsewhere it offers nothing (the page only
//! appears on Windows).

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatItem {
    pub id: String,
    pub category: String,
    pub title: String,
    pub desc: String,
    pub level: u8,
    pub on: bool,
    pub available: bool,
    pub needs_admin: bool,
    pub reversible: bool,
    pub after: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatReport {
    pub items: Vec<DebloatItem>,
    pub admin: bool,
    pub changed: usize,
}

const NOT_HERE: &str = "Debloat only exists on Windows.";

pub fn status() -> DebloatReport {
    DebloatReport::default()
}

pub fn apply(_on: &[String], _off: &[String]) -> Vec<String> {
    vec![NOT_HERE.into()]
}

pub fn undo_all() -> Vec<String> {
    vec![NOT_HERE.into()]
}

pub fn restore_point() -> Result<(), String> {
    Err(NOT_HERE.into())
}

pub fn restart_explorer() -> Result<(), String> {
    Err(NOT_HERE.into())
}
