//! What macOS and Linux share: input through polling, overlay windows through Tauri, and the
//! Windows-only features (colour matrix, zoom, optimizer, borderless windows, cleaning, game
//! profiles, Potato Mode, the FPS counter) as empty stand-ins.

pub mod autoclick;
pub mod borderless;
pub mod checkup;
pub mod cleaner;
pub mod credential;
pub mod cursor;
pub mod debloat;
pub mod diskmap;
pub mod fans;
pub mod fps;
pub mod games;
pub mod hardware;
pub mod hooks;
pub mod library;
pub mod mag;
pub mod optimizer;
pub mod potato;
pub mod procs;
pub mod scan;
pub mod shredder;
pub mod sysmon;
pub mod uninstall;
pub mod window;

/// Opens a folder in the file manager.
pub fn open_dir(dir: &std::path::Path) {
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let _ = std::process::Command::new(opener).arg(dir).spawn();
}

/// The program to start at login: the AppImage when Akmē runs from one, else this binary.
pub fn launcher() -> Result<std::path::PathBuf, String> {
    if let Some(p) = std::env::var_os("APPIMAGE").filter(|p| !p.is_empty()) {
        return Ok(p.into());
    }
    std::env::current_exe().map_err(|e| e.to_string())
}

pub fn relaunch_admin(_page: &str) -> Result<(), String> {
    Err("Only Akmē on Windows can restart as administrator.".into())
}

pub fn wait_for_exit(_pid: u32) {}

pub fn is_admin() -> bool {
    false
}

pub fn already_running(_identifier: &str) -> bool {
    false
}

pub fn upgrade_autostart() {}
