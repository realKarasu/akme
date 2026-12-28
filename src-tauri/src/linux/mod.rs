//! Linux (X11): gamma tables through XRandR, NVIDIA vibrance through `nvidia-settings`,
//! input through polling the X server and start at login through an XDG autostart entry.
//! There is no colour matrix, zoom or optimizer here.

pub mod display;
pub mod vib;

pub use crate::unix::{
    already_running, autoclick, borderless, checkup, cleaner, cursor, debloat, diskmap, fans, fps, games, hardware, hooks, is_admin,
    library, mag, open_dir, optimizer, potato, procs, relaunch_admin, shredder, sysmon, uninstall, upgrade_autostart, wait_for_exit,
    window,
};

use std::path::PathBuf;

pub fn note() -> Option<String> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
    wayland.then(|| {
        "Wayland session: screen colour and hotkeys only work in an X11 session. Pick \"on Xorg\" at the login screen to use them.".into()
    })
}

fn entry_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").filter(|v| !v.is_empty()).map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("autostart").join("akme.desktop"))
}

/// Luna, the app's name before Akmē: drops its autostart entry and says whether it was there.
pub fn forget_luna_autostart() -> bool {
    entry_path().is_some_and(|p| std::fs::remove_file(p.with_file_name("luna.desktop")).is_ok())
}

/// Nothing removed on Linux: the old luna package needs the package manager and root, and an
/// old AppImage is a single file the person can delete.
pub fn remove_luna_install() {}

pub mod shortcut {
    pub fn make(_from_luna: bool, _app_id: &str) {}
}

/// Quotes a path for the Exec key of a desktop entry.
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for ch in s.chars() {
        if matches!(ch, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

/// Start at login through `~/.config/autostart/akme.desktop`.
pub fn set_autostart(on: bool) -> Result<(), String> {
    let path = entry_path().ok_or("No home folder")?;
    if !on {
        return match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        };
    }
    let exe = crate::unix::launcher()?;
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Akmē\nComment=Display tuning for games\nExec={} --autostart\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        quote(&exe.display().to_string())
    );
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, entry).map_err(|e| e.to_string())
}

pub fn autostart_enabled() -> bool {
    entry_path().is_some_and(|p| p.exists())
}

#[cfg(test)]
mod tests {
    #[test]
    fn quotes_exec() {
        assert_eq!(super::quote("/opt/My Akmē/akme"), "\"/opt/My Akmē/akme\"");
        assert_eq!(super::quote("/a\"b"), "\"/a\\\"b\"");
    }
}
