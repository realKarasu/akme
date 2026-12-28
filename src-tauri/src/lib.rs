//! Akmē: per-screen display tuning, a crosshair overlay and, on Windows, gaming tweaks.
//!
//! The shared parts (engine, settings, gamma maths, updates) build everywhere; `plat` is the
//! module for the system Akmē was built for.

pub mod autoclick;
pub mod color;
pub mod gamma;
pub mod settings;
pub mod sharecode;
pub mod shredder;
pub mod vibrance;

mod checkup;
mod discord;
mod diskmap;
mod engine;
mod fit;
mod games;
mod input;
mod library;
mod photos;
mod scan;
mod screens;
mod sweep;
mod taskman;
mod uninstall;
mod update;

#[cfg(windows)]
mod win;
#[cfg(windows)]
use win as plat;

#[cfg(target_os = "macos")]
mod mac;
#[cfg(not(windows))]
mod unix;
#[cfg(target_os = "macos")]
use mac as plat;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as plat;

mod app {
    use crate::engine::{self, engine, Engine, EngineMsg, UiMsg};
    use crate::fit::WindowInfo;
    use crate::games::GamesStatus;
    use crate::plat::{self, display::MonitorInfo, hooks, optimizer, window::Overlay};
    use crate::settings::{self, DisplayMode, Fit, Settings};
    use crate::sharecode::{self, SharePayload};
    use crate::update::{self, UpdateStatus};
    use serde::Serialize;
    use std::collections::HashMap;
    use std::sync::mpsc::{channel, Sender};
    use std::sync::{Mutex, OnceLock};
    use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

    static ENGINE_TX: OnceLock<Mutex<Sender<EngineMsg>>> = OnceLock::new();

    fn post(msg: EngineMsg) {
        if let Some(tx) = ENGINE_TX.get() {
            if let Ok(tx) = tx.lock() {
                let _ = tx.send(msg);
            }
        }
    }

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct AppState {
        settings: Settings,
        monitors: Vec<MonitorInfo>,
        /// At least one screen gets its vibrance from the graphics driver.
        driver_vibrance: bool,
        /// The full-screen colour matrix and Ultra Zoom work here (Windows magnifier).
        magnifier: bool,
        /// "windows", "macos" or "linux".
        platform: &'static str,
        /// The Optimizer page has something to offer here.
        optimizer: bool,
        /// Something the user should know about this system (missing permission, Wayland).
        note: Option<String>,
        gamma_strength: HashMap<String, f64>,
        version: String,
        data_dir: String,
        autostart: bool,
        update: UpdateStatus,
        /// The page to open first, when Akmē restarted itself as administrator.
        start_page: Option<String>,
    }

    // ---------------- commands ----------------

    #[tauri::command]
    async fn get_state(app: AppHandle) -> AppState {
        let e = engine();
        AppState {
            settings: e.settings.clone(),
            monitors: e.monitors.clone(),
            driver_vibrance: e.driver_vibrance(),
            magnifier: plat::mag::available(),
            platform: std::env::consts::OS,
            optimizer: cfg!(windows),
            note: plat::note(),
            gamma_strength: e.gamma_strength.clone(),
            version: app.package_info().version.to_string(),
            data_dir: settings::data_dir().display().to_string(),
            autostart: plat::autostart_enabled(),
            update: update::status(),
            start_page: arg_after("--page"),
        }
    }

    #[tauri::command]
    async fn set_settings(settings: Settings) -> HashMap<String, f64> {
        let mut e = engine();
        e.set_settings(settings);
        e.gamma_strength.clone()
    }

    #[tauri::command]
    async fn reset_display() -> Settings {
        let mut e = engine();
        e.reset();
        e.settings.clone()
    }

    #[tauri::command]
    async fn start_bind_record() {
        engine().recording = true;
    }

    #[tauri::command]
    async fn cancel_bind_record() {
        engine().recording = false;
    }

    #[tauri::command]
    async fn optimizer_status() -> Vec<optimizer::TweakStatus> {
        optimizer::status()
    }

    #[tauri::command]
    async fn optimizer_set(id: String, on: bool) -> Result<Vec<optimizer::TweakStatus>, String> {
        optimizer::set(&id, on)?;
        Ok(optimizer::status())
    }

    #[derive(Serialize)]
    struct BulkResult {
        errors: Vec<String>,
        status: Vec<optimizer::TweakStatus>,
    }

    #[tauri::command]
    async fn optimizer_all() -> BulkResult {
        let errors = optimizer::optimize_all();
        BulkResult { errors, status: optimizer::status() }
    }

    #[tauri::command]
    async fn optimizer_undo_all() -> BulkResult {
        let errors = optimizer::undo_all();
        BulkResult { errors, status: optimizer::status() }
    }

    #[tauri::command]
    async fn clean_scan() -> crate::sweep::CleanReport {
        plat::cleaner::scan()
    }

    #[tauri::command]
    async fn clean_run(ids: Vec<String>) -> crate::sweep::CleanResult {
        plat::cleaner::run(&ids)
    }

    /// Opens the Full Disk Access list in System Settings. Only macOS has one.
    #[tauri::command]
    fn open_full_disk_access() -> Result<(), String> {
        #[cfg(target_os = "macos")]
        return plat::diskmap::open_full_disk_access();
        #[cfg(not(target_os = "macos"))]
        Err("Only macOS asks for Full Disk Access.".into())
    }

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct DebloatResult {
        errors: Vec<String>,
        report: plat::debloat::DebloatReport,
    }

    #[tauri::command]
    async fn debloat_status() -> plat::debloat::DebloatReport {
        plat::debloat::status()
    }

    /// Turns the switches in `on` on and the ones in `off` back, after an optional restore point.
    #[tauri::command]
    async fn debloat_apply(on: Vec<String>, off: Vec<String>, restore_point: bool) -> DebloatResult {
        let mut errors = Vec::new();
        if restore_point {
            if let Err(e) = plat::debloat::restore_point() {
                errors.push(format!("Restore point: {e}"));
            }
        }
        errors.extend(plat::debloat::apply(&on, &off));
        DebloatResult { errors, report: plat::debloat::status() }
    }

    #[tauri::command]
    async fn debloat_undo_all() -> DebloatResult {
        let errors = plat::debloat::undo_all();
        DebloatResult { errors, report: plat::debloat::status() }
    }

    #[tauri::command]
    async fn restart_explorer() -> Result<(), String> {
        plat::debloat::restart_explorer()
    }

    #[tauri::command]
    async fn cursor_status() -> plat::cursor::CursorStatus {
        plat::cursor::status()
    }

    #[tauri::command]
    async fn cursor_apply(roles: Vec<plat::cursor::CursorRole>, size: u32) -> Result<plat::cursor::CursorStatus, String> {
        plat::cursor::apply(&roles, size)
    }

    #[tauri::command]
    async fn cursor_import(folder: String, files: Vec<plat::cursor::PackFile>) -> Result<plat::cursor::CursorStatus, String> {
        plat::cursor::import(&folder, &files)
    }

    #[tauri::command]
    async fn cursor_reset() -> Result<plat::cursor::CursorStatus, String> {
        plat::cursor::reset()
    }

    #[tauri::command]
    async fn processes_snapshot() -> crate::taskman::ProcessSnapshot {
        tauri::async_runtime::spawn_blocking(plat::procs::snapshot).await.unwrap_or_default()
    }

    #[tauri::command]
    async fn process_end(key: String, pids: Vec<u32>) -> Result<u32, String> {
        plat::procs::end(&key, &pids)
    }

    #[tauri::command]
    async fn process_reveal(path: String) -> Result<(), String> {
        plat::procs::reveal(&path)
    }

    #[tauri::command]
    async fn startup_list() -> Vec<crate::taskman::StartupEntry> {
        tauri::async_runtime::spawn_blocking(plat::procs::startup_list).await.unwrap_or_default()
    }

    #[tauri::command]
    async fn checkup_run(app: AppHandle) -> Result<crate::checkup::CheckupReport, String> {
        use tauri::Emitter;
        let run = move || plat::checkup::run(|p| _ = app.emit("checkup-progress", p));
        tauri::async_runtime::spawn_blocking(run).await.map_err(|e| e.to_string())?
    }

    /// The performance diagnostic: settings that cost frames, then load tests.
    #[tauri::command]
    async fn perf_run(app: AppHandle, mode: crate::checkup::perf::PerfMode) -> Result<crate::checkup::perf::PerfReport, String> {
        use tauri::Emitter;
        let modules = app.path().resource_dir().ok().map(|d| d.join("pawnio"));
        let run = move || plat::checkup::perf::run(mode, modules, |p| _ = app.emit("perf-progress", p));
        tauri::async_runtime::spawn_blocking(run).await.map_err(|e| e.to_string())?
    }

    #[tauri::command]
    fn perf_cancel() {
        plat::checkup::perf::cancel();
    }

    /// Writes a diagnostic report to Downloads and shows it in the file manager.
    #[tauri::command]
    async fn perf_save(app: AppHandle, json: String, stamp: String) -> Result<String, String> {
        let stamp: String = stamp.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect();
        let dir = app.path().download_dir().map_err(|e| e.to_string())?;
        let path = dir.join(format!("akme-perf-{stamp}.json"));
        std::fs::write(&path, json).map_err(|e| e.to_string())?;
        let path = path.to_string_lossy().into_owned();
        _ = plat::procs::reveal(&path);
        Ok(path)
    }

    /// Installed programs and Store apps, for the Uninstaller page.
    #[tauri::command]
    async fn uninstall_list() -> Result<crate::uninstall::ProgramList, String> {
        tauri::async_runtime::spawn_blocking(plat::uninstall::list).await.map_err(|e| e.to_string())
    }

    /// Runs a program's own uninstaller (unless `force`), then looks for what it left.
    #[tauri::command]
    async fn uninstall_run(
        app: AppHandle,
        id: String,
        restore_point: bool,
        quiet: bool,
        force: bool,
    ) -> Result<crate::uninstall::UninstallOutcome, String> {
        use tauri::Emitter;
        let run = move || plat::uninstall::run(&id, restore_point, quiet, force, |p| _ = app.emit("uninstall-progress", p));
        tauri::async_runtime::spawn_blocking(run).await.map_err(|e| e.to_string())?
    }

    /// Deletes the leftovers the page ticked, out of the last scan only.
    #[tauri::command]
    async fn uninstall_remove(ids: Vec<String>) -> Result<crate::uninstall::RemoveResult, String> {
        tauri::async_runtime::spawn_blocking(move || plat::uninstall::remove(&ids)).await.map_err(|e| e.to_string())
    }

    /// Current Auto Clicker state and counters.
    #[tauri::command]
    async fn autoclick_status() -> crate::autoclick::AutoclickStatus {
        crate::autoclick::status()
    }

    /// Starts or stops the Auto Clicker from the page, with an optional start countdown.
    #[tauri::command]
    async fn autoclick_set(on: bool, delay_ms: u32) -> crate::autoclick::AutoclickStatus {
        crate::autoclick::set_active(on, delay_ms)
    }

    /// Current global screen cursor coordinates in physical pixels.
    #[tauri::command]
    async fn autoclick_cursor() -> (i32, i32) {
        plat::window::cursor_pos()
    }

    /// Multi-file picker for the File Shredder page.
    #[tauri::command]
    async fn shred_pick_files(window: tauri::WebviewWindow) -> Result<Vec<String>, String> {
        #[cfg(windows)]
        let owner = window.hwnd().ok().map(|h| h.0 as isize);
        #[cfg(not(windows))]
        let owner = {
            let _ = window;
            None
        };
        tauri::async_runtime::spawn_blocking(move || plat::shredder::pick_files(owner)).await.map_err(|e| e.to_string())?
    }

    /// Folder picker for the File Shredder page.
    #[tauri::command]
    async fn shred_pick_folder(window: tauri::WebviewWindow) -> Result<Option<String>, String> {
        #[cfg(windows)]
        let owner = window.hwnd().ok().map(|h| h.0 as isize);
        #[cfg(not(windows))]
        let owner = {
            let _ = window;
            None
        };
        tauri::async_runtime::spawn_blocking(move || plat::diskmap::pick_folder(owner)).await.map_err(|e| e.to_string())?
    }

    /// Inspects files or folders queued for shredding.
    #[tauri::command]
    async fn shred_inspect(paths: Vec<String>) -> Result<crate::shredder::ShredPlan, String> {
        tauri::async_runtime::spawn_blocking(move || crate::shredder::inspect(&paths)).await.map_err(|e| e.to_string())
    }

    /// Overwrites and deletes the targets.
    #[tauri::command]
    async fn shred_run(app: AppHandle, request: crate::shredder::ShredRequest) -> Result<crate::shredder::ShredResult, String> {
        use tauri::Emitter;
        let run = move || crate::shredder::run(request, |p| _ = app.emit("shred-progress", p));
        tauri::async_runtime::spawn_blocking(run).await.map_err(|e| e.to_string())
    }

    /// Starts an elevated copy of Akmē, then closes this one.
    #[tauri::command]
    async fn restart_admin(app: AppHandle, page: String) -> Result<(), String> {
        plat::relaunch_admin(&page)?;
        shutdown();
        app.exit(0);
        Ok(())
    }

    /// What is inside the PC, for the hardware page.
    #[tauri::command]
    async fn hardware_report() -> Result<plat::hardware::HardwareReport, String> {
        tauri::async_runtime::spawn_blocking(plat::hardware::report).await.map_err(|e| e.to_string())?
    }

    /// One live reading. The page calls it about once a second while it is open.
    #[tauri::command]
    async fn hardware_live(app: AppHandle) -> Result<plat::hardware::LiveReading, String> {
        let modules = app.path().resource_dir().ok().map(|d| d.join("pawnio"));
        tauri::async_runtime::spawn_blocking(move || plat::hardware::live(modules)).await.map_err(|e| e.to_string())?
    }

    /// The page closed: the counters and sensors are released.
    #[tauri::command]
    async fn hardware_stop() {
        plat::hardware::stop();
    }

    /// Installs the PawnIO driver shipped with Akmē. Windows asks first unless Akmē is administrator.
    #[tauri::command]
    async fn hardware_install_pawnio(app: AppHandle) -> Result<(), String> {
        let modules = pawnio_dir(&app);
        tauri::async_runtime::spawn_blocking(move || plat::hardware::install_pawnio(modules)).await.map_err(|e| e.to_string())?
    }

    /// The product photo of one part, looked up online once by its model name only, then
    /// read from the app data folder. Nothing is looked up while the setting is off.
    #[tauri::command]
    async fn hardware_photo(ask: crate::photos::name::Ask) -> Result<crate::photos::Photo, String> {
        let show = engine().settings.photos.show;
        if !show {
            return Ok(crate::photos::Photo { key: crate::photos::key_of(&ask), data_url: None, source: None });
        }
        crate::photos::photo(ask).await
    }

    /// Deletes the saved photos, so they are looked up again.
    #[tauri::command]
    async fn hardware_photos_forget() -> Result<(), String> {
        tauri::async_runtime::spawn_blocking(crate::photos::forget_all).await.map_err(|e| e.to_string())?
    }

    fn pawnio_dir(app: &AppHandle) -> Option<std::path::PathBuf> {
        app.path().resource_dir().ok().map(|d| d.join("pawnio"))
    }

    /// The fans page, read about once a second while it is open.
    #[tauri::command]
    async fn fans_status(app: AppHandle) -> Result<plat::fans::FansStatus, String> {
        let modules = pawnio_dir(&app);
        let saved = engine().settings.fans.clone();
        tauri::async_runtime::spawn_blocking(move || plat::fans::status(modules, saved)).await.map_err(|e| e.to_string())?
    }

    /// Saves the fan settings and lets them drive the fans.
    #[tauri::command]
    async fn fans_apply(app: AppHandle, settings: settings::FanSettings) -> Result<plat::fans::FansStatus, String> {
        let modules = pawnio_dir(&app);
        engine().set_fan_settings(settings.clone());
        tauri::async_runtime::spawn_blocking(move || plat::fans::apply(modules, settings)).await.map_err(|e| e.to_string())?
    }

    /// Every fan back to the motherboard and the drivers.
    #[tauri::command]
    async fn fans_restore_all() {
        tauri::async_runtime::spawn_blocking(plat::fans::restore_all).await.ok();
    }

    #[tauri::command]
    async fn fans_calibrate(id: String) -> Result<(), String> {
        plat::fans::calibrate(&id)
    }

    /// The page closed. Fans Akmē drives keep being driven.
    #[tauri::command]
    async fn fans_stop() {
        tauri::async_runtime::spawn_blocking(plat::fans::unwatch).await.ok();
    }

    #[tauri::command]
    async fn borderless_windows() -> Vec<WindowInfo> {
        plat::borderless::list()
    }

    #[tauri::command]
    async fn borderless_apply(id: i64, fit: Fit) -> Result<Vec<WindowInfo>, String> {
        let monitors = engine().monitors.clone();
        plat::borderless::apply(id, &fit, &monitors)?;
        Ok(plat::borderless::list())
    }

    #[tauri::command]
    async fn borderless_restore(id: i64) -> Result<Vec<WindowInfo>, String> {
        plat::borderless::restore(id)?;
        Ok(plat::borderless::list())
    }

    #[tauri::command]
    async fn display_modes(monitor: String) -> Vec<DisplayMode> {
        plat::games::modes(&monitor)
    }

    #[tauri::command]
    async fn installed_games() -> Vec<crate::library::InstalledGame> {
        crate::library::installed()
    }

    #[tauri::command]
    async fn games_status() -> GamesStatus {
        crate::games::status()
    }

    #[tauri::command]
    async fn potato_set(on: bool) -> Result<GamesStatus, String> {
        crate::games::set_potato(on)
    }

    #[tauri::command]
    async fn share_encode(payload: SharePayload) -> Result<String, String> {
        sharecode::encode(&payload)
    }

    #[tauri::command]
    async fn share_decode(code: String) -> Result<SharePayload, String> {
        sharecode::decode(&code)
    }

    #[tauri::command]
    async fn set_autostart(on: bool) -> Result<bool, String> {
        plat::set_autostart(on)?;
        Ok(plat::autostart_enabled())
    }

    fn background_path() -> std::path::PathBuf {
        settings::data_dir().join("background.txt")
    }

    #[tauri::command]
    async fn get_background() -> Option<String> {
        std::fs::read_to_string(background_path()).ok()
    }

    #[tauri::command]
    async fn set_background(data: Option<String>) -> Result<(), String> {
        match data {
            Some(d) => {
                if !d.starts_with("data:image/") {
                    return Err("Only pictures can be used as a background.".into());
                }
                std::fs::create_dir_all(settings::data_dir()).map_err(|e| e.to_string())?;
                std::fs::write(background_path(), d).map_err(|e| e.to_string())
            }
            None => {
                let _ = std::fs::remove_file(background_path());
                Ok(())
            }
        }
    }

    #[tauri::command]
    async fn open_data_dir() {
        let dir = settings::data_dir();
        let _ = std::fs::create_dir_all(&dir);
        plat::open_dir(&dir);
    }

    #[tauri::command]
    async fn quit_app(app: AppHandle) {
        quit_akme(&app);
    }

    #[tauri::command]
    async fn update_status() -> UpdateStatus {
        update::status()
    }

    /// Checks now, whatever the auto-update switch says, and downloads what it finds.
    #[tauri::command]
    async fn update_check(app: AppHandle) -> UpdateStatus {
        update::check_and_download(&app).await;
        update::status()
    }

    /// Installs the downloaded update and starts Akmē again.
    #[tauri::command]
    async fn update_install() -> Result<(), String> {
        shutdown();
        update::install_now(true)
    }

    /// tauri.conf.json's identifier, which names the single-instance window.
    const IDENTIFIER: &str = "app.akme.displaytuner";

    /// The value that follows `flag` on the command line.
    fn arg_after(flag: &str) -> Option<String> {
        let mut args = std::env::args().skip_while(|a| a != flag);
        args.next()?;
        args.next()
    }

    fn shutdown() {
        // Fans first: they must go back to the firmware even if the rest fails.
        plat::fans::restore_all();
        crate::autoclick::shutdown();
        if engine::engine_ready() {
            engine().shutdown();
        }
    }

    /// Every way out of Akmē: screens back to normal, then a waiting update is installed.
    fn quit_akme(app: &AppHandle) {
        shutdown();
        update::install_pending_on_quit();
        app.exit(0);
    }

    // ---------------- windows and tray ----------------

    fn show_main(app: &AppHandle) {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
    }

    fn overlay(app: &AppHandle, label: &str, page: &str, size: f64) -> Option<Overlay> {
        let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
            .title(format!("Akmē {label}"))
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(false)
            .visible(false)
            .inner_size(size, size);
        // Windows gets the same through extended styles in make_overlay.
        #[cfg(not(windows))]
        let builder = builder.focusable(false).visible_on_all_workspaces(true);
        let w = builder.build().ok()?;
        let _ = w.set_ignore_cursor_events(true);
        Overlay::from_window(&w)
    }

    fn build_tray(app: &AppHandle) -> tauri::Result<()> {
        let open = MenuItem::with_id(app, "open", "Open Akmē", true, None::<&str>)?;
        let tuning = CheckMenuItem::with_id(app, "tuning", "Tuning on", true, true, None::<&str>)?;
        let crosshair = CheckMenuItem::with_id(app, "crosshair", "Crosshair", true, false, None::<&str>)?;
        let reset = MenuItem::with_id(app, "reset", "Reset display", true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", "Quit Akmē", true, None::<&str>)?;
        let sep1 = PredefinedMenuItem::separator(app)?;
        let sep2 = PredefinedMenuItem::separator(app)?;
        let menu = Menu::with_items(app, &[&open, &sep1, &tuning, &crosshair, &reset, &sep2, &quit])?;

        let mut builder = TrayIconBuilder::with_id("akme")
            .tooltip("Akmē")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, event| match event.id.as_ref() {
                "open" => show_main(app),
                "tuning" => post(EngineMsg::ToggleTuning),
                "crosshair" => post(EngineMsg::ToggleCrosshair),
                "reset" => post(EngineMsg::Reset),
                "quit" => quit_akme(app),
                _ => {}
            })
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                    show_main(tray.app_handle());
                }
            });
        if let Some(icon) = app.default_window_icon() {
            builder = builder.icon(icon.clone());
        }
        builder.build(app)?;

        // Keeps the check marks in step with the engine, outside the engine lock.
        let (ui_tx, ui_rx) = channel::<UiMsg>();
        let tuning_item = tuning.clone();
        let crosshair_item = crosshair.clone();
        std::thread::Builder::new()
            .name("akme-tray".into())
            .spawn(move || {
                while let Ok(UiMsg::Tray { tuning, crosshair }) = ui_rx.recv() {
                    let _ = tuning_item.set_checked(tuning);
                    let _ = crosshair_item.set_checked(crosshair);
                }
            })
            .ok();
        app.manage(TraySender(Mutex::new(ui_tx)));
        Ok(())
    }

    struct TraySender(Mutex<Sender<UiMsg>>);

    pub fn run() {
        // A panic must never leave the screens tinted.
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            crate::autoclick::shutdown();
            engine::restore_from_file();
            engine::restore_vibrance_after_panic();
            plat::games::restore_all_modes();
            plat::potato::stop_after_panic();
            plat::fps::stop();
            plat::fans::restore_after_panic();
            default_hook(info);
        }));

        let autostarted = std::env::args().any(|a| a == "--autostart");
        // Restarted as administrator: let the old copy close first, or it would keep the single instance.
        if let Some(pid) = arg_after("--after").and_then(|p| p.parse().ok()) {
            plat::wait_for_exit(pid);
        } else if cfg!(windows) && !plat::is_admin() && !plat::already_running(IDENTIFIER) && settings::load().app.run_as_admin {
            // Every page works as administrator: ask Windows once, here. A refused prompt
            // carries on without it.
            if plat::relaunch_admin(&arg_after("--page").unwrap_or_default()).is_ok() {
                return;
            }
        }

        let app = tauri::Builder::default()
            .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
            .plugin(tauri_plugin_updater::Builder::new().build())
            .invoke_handler(tauri::generate_handler![
                get_state,
                set_settings,
                reset_display,
                start_bind_record,
                cancel_bind_record,
                optimizer_status,
                optimizer_set,
                optimizer_all,
                optimizer_undo_all,
                clean_scan,
                clean_run,
                open_full_disk_access,
                debloat_status,
                debloat_apply,
                debloat_undo_all,
                restart_explorer,
                cursor_status,
                cursor_apply,
                cursor_import,
                cursor_reset,
                processes_snapshot,
                process_end,
                process_reveal,
                startup_list,
                checkup_run,
                perf_run,
                perf_cancel,
                perf_save,
                uninstall_list,
                uninstall_run,
                uninstall_remove,
                autoclick_status,
                autoclick_set,
                autoclick_cursor,
                shred_pick_files,
                shred_pick_folder,
                shred_inspect,
                shred_run,
                restart_admin,
                hardware_report,
                hardware_live,
                hardware_stop,
                hardware_install_pawnio,
                hardware_photo,
                hardware_photos_forget,
                fans_status,
                fans_apply,
                fans_restore_all,
                fans_calibrate,
                fans_stop,
                borderless_windows,
                borderless_apply,
                borderless_restore,
                display_modes,
                installed_games,
                games_status,
                potato_set,
                share_encode,
                share_decode,
                set_autostart,
                get_background,
                set_background,
                open_data_dir,
                quit_app,
                update_status,
                update_check,
                update_install,
                crate::scan::commands::scan_pick,
                crate::scan::commands::scan_file,
                crate::scan::commands::scan_defender,
                crate::scan::commands::scan_key_status,
                crate::scan::commands::scan_key_save,
                crate::scan::commands::scan_key_remove,
                crate::scan::commands::scan_vt_lookup,
                crate::scan::commands::scan_vt_upload,
                crate::scan::commands::scan_vt_cancel,
                crate::scan::commands::scan_history,
                crate::scan::commands::scan_history_clear,
                crate::scan::commands::scan_open,
                crate::discord::discord_sign_in,
                crate::discord::discord_sign_out,
                crate::discord::discord_qr_start,
                crate::discord::discord_qr_stop,
                crate::discord::discord_web_sign_in,
                crate::discord::discord_profile,
                crate::discord::discord_set_presence,
                crate::discord::discord_set_name,
                crate::discord::discord_set_bio,
                crate::discord::discord_set_avatar,
                crate::discord::discord_relations,
                crate::discord::discord_relations_start,
                crate::discord::discord_guilds,
                crate::discord::discord_conversations,
                crate::discord::discord_scan_start,
                crate::discord::discord_delete_start,
                crate::discord::discord_job_control,
                crate::discord::discord_jobs,
                crate::diskmap::commands::disk_drives,
                crate::diskmap::commands::disk_pick_folder,
                crate::diskmap::commands::disk_scan,
                crate::diskmap::commands::disk_cancel,
                crate::diskmap::commands::disk_children,
                crate::diskmap::commands::disk_map,
                crate::diskmap::commands::disk_largest,
                crate::diskmap::commands::disk_types,
                crate::diskmap::commands::disk_reveal,
                crate::diskmap::commands::disk_delete
            ])
            .setup(move |app| {
                let handle = app.handle().clone();
                build_tray(&handle)?;
                let ui_tx = handle.state::<TraySender>().0.lock().map(|t| t.clone()).expect("tray channel");

                // First start after the rename from Luna: bring its settings and autostart over.
                let moved = settings::move_from_luna();
                let settings = settings::load();
                // Luna's start entry goes either way; the copied settings decide whether Akmē starts instead.
                let luna_started = plat::forget_luna_autostart();
                if (luna_started || moved.settings) && settings.app.start_with_windows {
                    let _ = plat::set_autostart(true);
                }
                // Shortcuts first: an update from Luna made none, and Luna's leave with it.
                plat::shortcut::make(moved.whole, &app.config().identifier);
                // Luna goes only once all its files are across, so nothing is lost with it.
                if moved.whole {
                    plat::remove_luna_install();
                }
                let start_hidden = autostarted && settings.app.start_minimized;
                // Potato Mode left on by a run that did not quit cleanly goes off first.
                plat::potato::recover();
                // Administrator: a Run entry becomes a logon task, and PawnIO comes with Akmē.
                let install_pawnio = settings.app.install_pawnio;
                let modules = pawnio_dir(&handle);
                std::thread::spawn(move || {
                    plat::upgrade_autostart();
                    if install_pawnio && plat::is_admin() && !plat::hardware::pawnio_installed() {
                        let _ = plat::hardware::install_pawnio(modules);
                    }
                });
                // Off unless the user turned on "Apply at startup".
                plat::fans::apply_at_startup(pawnio_dir(&handle), settings.fans.clone());
                Engine::start(handle.clone(), ui_tx, settings);
                plat::borderless::watch(|| {
                    let e = engine();
                    Some((e.settings.borderless.clone(), e.monitors.clone()))
                });

                let crosshair = overlay(&handle, "crosshair", "crosshair.html", engine::CROSSHAIR_SIZE as f64);
                let wheel = overlay(&handle, "wheel", "wheel.html", engine::WHEEL_SIZE as f64);
                let fps = overlay(&handle, "fps", "fps.html", engine::FPS_WIDTH as f64);
                engine().set_overlay_windows(crosshair, wheel, fps);
                crate::games::start(handle.clone());

                // Engine thread: hook events, tray actions and a one-second tick.
                let (tx, rx) = channel::<EngineMsg>();
                let _ = ENGINE_TX.set(Mutex::new(tx.clone()));
                let (hook_tx, hook_rx) = channel::<hooks::HookEvent>();
                hooks::start(hook_tx);
                let fwd = tx.clone();
                std::thread::Builder::new().name("akme-hook-forward".into()).spawn(move || {
                    while let Ok(e) = hook_rx.recv() {
                        if fwd.send(EngineMsg::Hook(e)).is_err() {
                            break;
                        }
                    }
                })?;
                let tick = tx.clone();
                std::thread::Builder::new().name("akme-tick".into()).spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                    if tick.send(EngineMsg::Tick).is_err() {
                        break;
                    }
                })?;
                std::thread::Builder::new().name("akme-engine".into()).spawn(move || {
                    while let Ok(msg) = rx.recv() {
                        engine().handle(msg);
                    }
                })?;

                if !start_hidden {
                    show_main(&handle);
                }
                update::start(handle.clone());
                Ok(())
            })
            .on_window_event(|window, event| {
                if window.label() != "main" {
                    return;
                }
                if let WindowEvent::Focused(on) = event {
                    crate::input::MAIN_FOCUSED.store(*on, std::sync::atomic::Ordering::Relaxed);
                }
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let to_tray = engine::engine_ready() && engine().settings.app.close_to_tray;
                    if to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        quit_akme(window.app_handle());
                    }
                }
            })
            .build(tauri::generate_context!())
            .expect("error while building Akmē");

        app.run(|_app, event| match event {
            RunEvent::ExitRequested { .. } | RunEvent::Exit => shutdown(),
            _ => {}
        });
    }
}

pub fn run() {
    app::run()
}
