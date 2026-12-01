//! Akmē keeps secrets in Windows Credential Manager only (the Discord pages only appear there).

const NOT_HERE: &str = "Akmē only keeps a Discord token on Windows.";

pub fn write(_target: &str, _secret: &str) -> Result<(), String> {
    Err(NOT_HERE.into())
}

pub fn read(_target: &str) -> Option<String> {
    None
}

pub fn delete(_target: &str) {}
