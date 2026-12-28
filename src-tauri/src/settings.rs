//! Settings saved as JSON in Akmē's data folder (see `data_dir`).
//! Every struct uses `#[serde(default)]` so older or partial files still load.

use crate::color::ColorParams;
use crate::gamma::Tone;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Bind {
    /// Windows virtual-key code. Mouse buttons use the mouse VK codes
    /// (1 left, 2 right, 4 middle, 5 back, 6 forward).
    pub vk: u32,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Binds {
    pub zoom: Option<Bind>,
    pub tuning: Option<Bind>,
    pub color: Vec<Option<Bind>>,
    pub wheel: Option<Bind>,
    /// Switches the window in front between borderless and its normal frame.
    pub borderless: Option<Bind>,
    /// Shows or hides the FPS counter.
    pub fps: Option<Bind>,
    /// Turns Potato Mode on or off.
    pub potato: Option<Bind>,
    /// Starts or holds the Auto Clicker.
    pub autoclick: Option<Bind>,
}

/// Mouse button pressed by the Auto Clicker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ClickButton {
    #[default]
    Left,
    Right,
    Middle,
}

/// Single or double click per cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ClickAction {
    #[default]
    Single,
    Double,
}

/// How the shortcut drives the Auto Clicker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ClickTrigger {
    #[default]
    Toggle,
    Hold,
}

/// Where each click lands on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ClickLocation {
    #[default]
    Cursor,
    Fixed,
}

/// Saved Auto Clicker configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoclickSettings {
    pub button: ClickButton,
    pub action: ClickAction,
    pub trigger: ClickTrigger,
    /// Base interval between clicks in milliseconds, 1 to 60_000.
    pub interval_ms: u32,
    /// Random +/- jitter added to each interval in milliseconds, 0 to 5_000.
    pub jitter_ms: u32,
    /// How long the button stays held down per click in milliseconds, 1 to 250.
    pub hold_ms: u32,
    /// Maximum clicks per run; 0 means unlimited.
    pub limit: u32,
    pub location: ClickLocation,
    pub x: i32,
    pub y: i32,
    /// Pauses clicking while Akmē's own window is in front.
    pub skip_akme: bool,
}

impl AutoclickSettings {
    /// Returns a copy with all numeric bounds enforced.
    pub fn clamped(&self) -> Self {
        Self {
            button: self.button,
            action: self.action,
            trigger: self.trigger,
            interval_ms: self.interval_ms.clamp(1, 60_000),
            jitter_ms: self.jitter_ms.min(5_000),
            hold_ms: self.hold_ms.clamp(1, 250),
            limit: self.limit.min(10_000_000),
            location: self.location,
            x: self.x,
            y: self.y,
            skip_akme: self.skip_akme,
        }
    }
}

impl Default for AutoclickSettings {
    fn default() -> Self {
        Self {
            button: ClickButton::Left,
            action: ClickAction::Single,
            trigger: ClickTrigger::Toggle,
            interval_ms: 100,
            jitter_ms: 0,
            hold_ms: 12,
            limit: 0,
            location: ClickLocation::Cursor,
            x: 0,
            y: 0,
            skip_akme: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GammaPreset {
    pub id: String,
    pub name: String,
    pub builtin: bool,
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ColorPreset {
    pub id: String,
    pub name: String,
    pub builtin: bool,
    pub color: ColorParams,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Zoom {
    /// 1.5 to 8.
    pub factor: f64,
    pub monitor: String,
}

impl Default for Zoom {
    fn default() -> Self {
        Zoom { factor: 2.5, monitor: String::new() }
    }
}

/// Where a borderless window goes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Fit {
    /// "stay" (frame off, same size and place), "fill" (whole screen), "keep" (the game's own
    /// size, centred), a ratio such as "16:9", or "custom" (`width` x `height`), centred.
    pub mode: String,
    /// Monitor device name, empty = the screen the window is on.
    pub monitor: String,
    pub width: i32,
    pub height: i32,
}

impl Default for Fit {
    fn default() -> Self {
        Fit { mode: "stay".into(), monitor: String::new(), width: 1920, height: 1080 }
    }
}

/// A game made borderless by itself as soon as its window opens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct BorderlessGame {
    /// File name of the program, like `game.exe`.
    pub exe: String,
    /// Window title when it was remembered, for the list.
    pub name: String,
    pub fit: Fit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Borderless {
    /// Used by the key and the Make borderless button.
    pub fit: Fit,
    pub games: Vec<BorderlessGame>,
}

/// A screen mode: size in pixels and refresh rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DisplayMode {
    pub width: i32,
    pub height: i32,
    pub hz: i32,
}

/// A mode for one more screen while a game runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ScreenMode {
    /// Monitor device name.
    pub monitor: String,
    pub mode: DisplayMode,
}

/// What Akmē changes while one game runs. Everything goes back when it closes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameProfile {
    /// File name of the program, like `game.exe`.
    pub exe: String,
    /// Shown in the list.
    pub name: String,
    pub enabled: bool,
    /// Monitor device name for the gamma preset and the screen mode, empty = the selected screen.
    pub monitor: String,
    /// Gamma preset id, empty = leave the screen as it is.
    pub gamma: String,
    /// Colour preset id, empty = leave the colour as it is.
    pub color: String,
    /// "" (leave it), "off", "on", or "slot0" to "slot7" for a saved crosshair.
    pub crosshair: String,
    /// Screen mode while the game runs, none = leave it.
    pub mode: Option<DisplayMode>,
    /// Modes for the other screens, set before the game's own screen. A fast mode on one
    /// screen can need a slower one on another.
    pub other_modes: Vec<ScreenMode>,
    /// Potato Mode while the game runs.
    pub potato: bool,
}

impl Default for GameProfile {
    fn default() -> Self {
        GameProfile {
            exe: String::new(),
            name: String::new(),
            enabled: true,
            monitor: String::new(),
            gamma: String::new(),
            color: String::new(),
            crosshair: String::new(),
            mode: None,
            other_modes: Vec::new(),
            potato: false,
        }
    }
}

/// The FPS counter in a corner of a screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FpsSettings {
    pub enabled: bool,
    /// "topLeft", "topRight", "bottomLeft" or "bottomRight".
    pub corner: String,
    /// Monitor device name, empty = primary.
    pub monitor: String,
    /// A graph of the last frame times under the numbers.
    pub graph: bool,
    /// Processor, graphics card and memory under the numbers.
    pub details: bool,
    /// Frames per second, frame time and 1% low. Off leaves the PC details alone.
    pub show_fps: bool,
    /// How dark the plate behind the numbers is, 0 to 100. 0 takes it away.
    pub background: u32,
    /// Colour of the numbers, "#rrggbb".
    pub color: String,
    /// Size in percent, 75 to 200.
    pub size: u32,
}

impl Default for FpsSettings {
    fn default() -> Self {
        FpsSettings {
            enabled: false,
            corner: "topLeft".into(),
            monitor: String::new(),
            graph: false,
            details: false,
            show_fps: true,
            background: 72,
            color: "#f2f4f7".into(),
            size: 100,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Crosshair {
    pub design: String,
    pub color: String,
    pub ring: f64,
    pub length: f64,
    pub gap: f64,
    pub thickness: f64,
    pub dot: f64,
    pub outline: f64,
    pub opacity: f64,
}

impl Default for Crosshair {
    fn default() -> Self {
        Crosshair {
            design: "classic".into(),
            color: "#3dff8b".into(),
            ring: 10.0,
            length: 8.0,
            gap: 4.0,
            thickness: 2.0,
            dot: 2.0,
            outline: 1.0,
            opacity: 100.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CrosshairSettings {
    pub enabled: bool,
    pub monitor: String,
    /// Global Ctrl+Alt+Shift+F11 toggle. Off by default.
    pub hotkey: bool,
    pub current: Crosshair,
    pub slots: Vec<Option<Crosshair>>,
    pub slot_names: Vec<String>,
}

impl Default for CrosshairSettings {
    fn default() -> Self {
        CrosshairSettings {
            enabled: false,
            monitor: String::new(),
            hotkey: false,
            current: Crosshair::default(),
            slots: vec![None; 8],
            slot_names: vec![String::new(); 8],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Theme {
    /// "sky" (the skin's own background) or "custom". Older files may say "nebula", read as "sky".
    pub background: String,
    pub accent: String,
    /// 0 to 100.
    pub effect: f64,
    pub font: String,
    pub radius: String,
    /// Whole look: "akme" (default), "nebula", "observatoire", "calibration", "terrain" or "studio".
    pub skin: String,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            background: "sky".into(),
            accent: "#ff4d5a".into(),
            effect: 60.0,
            font: "hanken".into(),
            radius: "soft".into(),
            skin: "akme".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppPrefs {
    pub start_with_windows: bool,
    pub start_minimized: bool,
    pub close_to_tray: bool,
    /// Checks GitHub for a newer signed version and installs it.
    pub auto_update: bool,
    /// Windows: start as administrator every time, so every page works.
    pub run_as_admin: bool,
    /// Windows: installs the PawnIO driver shipped with Akmē when it is missing.
    pub install_pawnio: bool,
}

/// Product photos on the hardware page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PhotoSettings {
    /// Looks each part's photo up online once, by its model name only.
    pub show: bool,
    /// Photo keys the user marked as wrong.
    pub hidden: Vec<String>,
}

impl Default for PhotoSettings {
    fn default() -> Self {
        PhotoSettings { show: true, hidden: Vec::new() }
    }
}

impl Default for AppPrefs {
    fn default() -> Self {
        AppPrefs {
            start_with_windows: false,
            start_minimized: false,
            close_to_tray: true,
            auto_update: true,
            run_as_admin: true,
            install_pawnio: true,
        }
    }
}

/// The mouse pointer Akmē draws for Windows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CursorSettings {
    /// "classic", "sharp", "round" or "dot".
    pub design: String,
    /// Fill colour, "#rrggbb".
    pub color: String,
    /// Outline colour, "#rrggbb".
    pub outline: String,
    /// Pointer size in pixels, 32 to 128.
    pub size: u32,
}

impl Default for CursorSettings {
    fn default() -> Self {
        CursorSettings { design: "classic".into(), color: "#ffffff".into(), outline: "#101216".into(), size: 32 }
    }
}

/// How Akmē drives one fan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum FanMode {
    /// Left to the motherboard or the graphics driver.
    #[default]
    Auto,
    Fixed,
    Curve,
}

/// What a fan does when its temperature source stops answering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum FanFailure {
    /// Full speed.
    #[default]
    Full,
    /// Back to the motherboard or the driver.
    Auto,
}

/// One point of a fan curve: at this temperature, this duty.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CurvePoint {
    pub temp: f32,
    pub percent: f32,
}

/// Settings of one fan, keyed by the fan's id ("board:0:1" or "gpu:<luid>").
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FanProfile {
    pub id: String,
    /// The user's name for the fan, empty for the chip's.
    pub label: String,
    pub mode: FanMode,
    /// Duty in Fixed mode, in percent.
    pub fixed: f32,
    pub points: Vec<CurvePoint>,
    /// Temperature sources of the curve ("cpu", "gpu:<luid>", "board:0:t2"); the hottest one counts.
    pub sources: Vec<String>,
    /// Degrees the temperature must fall before the fan slows down.
    pub hysteresis: f32,
    /// Largest duty change per second, in percent.
    pub step: f32,
    /// This header cools the processor: the duty never goes under 20 % unless `force_zero`.
    pub cpu_fan: bool,
    /// Lets a case or graphics fan stop at 0 %.
    pub allow_zero: bool,
    /// Lets even the processor fan go under 20 %. Off unless the user forces it.
    pub force_zero: bool,
    pub on_failure: FanFailure,
}

impl Default for FanProfile {
    fn default() -> Self {
        FanProfile {
            id: String::new(),
            label: String::new(),
            mode: FanMode::Auto,
            fixed: 50.0,
            points: vec![
                CurvePoint { temp: 30.0, percent: 25.0 },
                CurvePoint { temp: 50.0, percent: 40.0 },
                CurvePoint { temp: 70.0, percent: 70.0 },
                CurvePoint { temp: 85.0, percent: 100.0 },
            ],
            sources: vec!["cpu".into()],
            hysteresis: 3.0,
            step: 5.0,
            cpu_fan: false,
            allow_zero: false,
            force_zero: false,
            on_failure: FanFailure::Full,
        }
    }
}

/// The fans page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FanSettings {
    /// Applies the saved fan settings when Akmē starts. Off unless the user turns it on.
    pub apply_at_startup: bool,
    pub fans: Vec<FanProfile>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub tuning_on: bool,
    pub selected_monitor: String,
    /// Tone per monitor device name.
    pub tones: HashMap<String, Tone>,
    /// Colour applies to every screen.
    pub color: ColorParams,
    /// Monitor -> gamma preset id currently applied (for labels).
    pub active_gamma: HashMap<String, String>,
    pub active_color: String,
    pub zoom: Zoom,
    pub borderless: Borderless,
    pub binds: Binds,
    /// Four preset ids for the colour keys.
    pub color_keys: Vec<String>,
    /// Preset ids shown in the look wheel.
    pub wheel_presets: Vec<String>,
    pub gamma_presets: Vec<GammaPreset>,
    pub color_presets: Vec<ColorPreset>,
    pub presets_seeded: bool,
    pub crosshair: CrosshairSettings,
    /// Looks, screen mode and Potato Mode per game.
    pub games: Vec<GameProfile>,
    pub fps: FpsSettings,
    pub cursor: CursorSettings,
    pub theme: Theme,
    pub app: AppPrefs,
    pub fans: FanSettings,
    pub photos: PhotoSettings,
    pub autoclick: AutoclickSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            version: VERSION,
            tuning_on: true,
            selected_monitor: String::new(),
            tones: HashMap::new(),
            color: ColorParams::default(),
            active_gamma: HashMap::new(),
            active_color: String::new(),
            zoom: Zoom::default(),
            borderless: Borderless::default(),
            binds: Binds { wheel: Some(Bind { vk: 0x76, label: "F7".into() }), color: vec![None; 4], ..Binds::default() },
            color_keys: vec![String::new(); 4],
            wheel_presets: Vec::new(),
            gamma_presets: Vec::new(),
            color_presets: Vec::new(),
            presets_seeded: false,
            crosshair: CrosshairSettings::default(),
            games: Vec::new(),
            fps: FpsSettings::default(),
            cursor: CursorSettings::default(),
            theme: Theme::default(),
            app: AppPrefs::default(),
            fans: FanSettings::default(),
            photos: PhotoSettings::default(),
            autoclick: AutoclickSettings::default(),
        }
    }
}

/// `%APPDATA%\Akme` on Windows, `~/Library/Application Support/Akme` on macOS,
/// `$XDG_CONFIG_HOME/akme` (or `~/.config/akme`) on Linux.
pub fn data_dir() -> PathBuf {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        return var("APPDATA").unwrap_or_else(std::env::temp_dir).join("Akme");
    }
    let home = var("HOME").unwrap_or_else(std::env::temp_dir);
    if cfg!(target_os = "macos") {
        return home.join("Library").join("Application Support").join("Akme");
    }
    var("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config")).join("akme")
}

/// The settings format. 2: the app became Akmē, with its own look as the default.
pub const VERSION: u32 = 2;

/// Where Luna, the app's name before Akmē, kept its settings.
fn luna_dir() -> PathBuf {
    let dir = data_dir();
    let name = if cfg!(any(windows, target_os = "macos")) { "Luna" } else { "luna" };
    dir.with_file_name(name)
}

/// First start after the rename: copies Luna's folder (settings, presets, pointer files)
/// when Akmē has no settings yet. Luna's folder stays, a pointer in use may still read from it.
pub fn move_from_luna() -> Moved {
    copy_settings_folder(&luna_dir(), &data_dir())
}

/// What the copy from Luna did on this start.
#[derive(Debug, Default, PartialEq)]
pub struct Moved {
    /// Luna's settings landed in the new folder on this start.
    pub settings: bool,
    /// Every file is across, now or after an earlier start left some behind.
    pub whole: bool,
}

/// Left in the new folder while some of Luna's files are still to copy.
const PENDING: &str = "luna-copy-pending";

/// Copies `old` into `new` unless `new` already has settings. settings.json goes last and
/// whole, so a start cut short copies again the next time. A file that cannot be copied (locked,
/// unreadable) does not hold the settings back: it is tried again on the next starts, without
/// replacing files the new folder has by then.
fn copy_settings_folder(old: &std::path::Path, new: &std::path::Path) -> Moved {
    const SETTINGS: &str = "settings.json";
    let first = !new.join(SETTINGS).exists() && old.join(SETTINGS).is_file();
    if !first && !new.join(PENDING).exists() {
        return Moved::default();
    }
    if !first && !old.is_dir() {
        // Luna's folder went away in the meantime: nothing is left to bring over.
        let _ = std::fs::remove_file(new.join(PENDING));
        return Moved::default();
    }
    if first && (std::fs::create_dir_all(new).is_err() || std::fs::write(new.join(PENDING), "").is_err()) {
        return Moved::default();
    }
    let mut whole = copy_dir(old, new, Some(SETTINGS), first);
    let settings = first && copy_file(&old.join(SETTINGS), &new.join(SETTINGS));
    whole &= settings || !first;
    // Done only once the marker is gone, so a marker that stays never reports the move twice.
    let whole = whole && std::fs::remove_file(new.join(PENDING)).is_ok();
    Moved { settings, whole }
}

/// Copies one file through a ".part" file renamed at the end, so a copy cut short never
/// leaves a half file under the real name.
fn copy_file(from: &std::path::Path, to: &std::path::Path) -> bool {
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    if std::fs::copy(from, &part).is_ok() && std::fs::rename(&part, to).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(&part);
    false
}

/// Copies files and folders, leaving out `skip` at the top and links, so nothing outside
/// `from` is read. Without `replace`, files already in `to` stay as they are. False when
/// something could not be copied.
fn copy_dir(from: &std::path::Path, to: &std::path::Path, skip: Option<&str>, replace: bool) -> bool {
    let Ok(entries) = std::fs::read_dir(from) else { return false };
    if std::fs::create_dir_all(to).is_err() {
        return false;
    }
    let mut whole = true;
    for entry in entries {
        let Ok(entry) = entry else {
            whole = false;
            continue;
        };
        let (Ok(kind), name) = (entry.file_type(), entry.file_name()) else {
            whole = false;
            continue;
        };
        let target = to.join(&name);
        if skip.is_some_and(|s| name == s) || name == PENDING {
            continue;
        }
        if kind.is_dir() {
            whole &= copy_dir(&entry.path(), &target, None, replace);
        } else if kind.is_file() && (replace || !target.is_file()) {
            whole &= copy_file(&entry.path(), &target);
        }
    }
    whole
}

/// Brings settings saved by an older version up to date.
fn upgrade(mut s: Settings) -> Settings {
    if s.version < 2 {
        // Luna to Akmē: the new look, unless the person had picked a picture of their own.
        s.theme.skin = "akme".into();
        s.theme.accent = "#ff4d5a".into();
        if s.theme.background != "custom" {
            s.theme.background = "sky".into();
        }
    }
    s.version = VERSION;
    s
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn load() -> Settings {
    match std::fs::read_to_string(settings_path()) {
        Ok(text) => serde_json::from_str(&text).map(upgrade).unwrap_or_else(|_| {
            // Keep the broken file for the person to inspect, start fresh.
            let _ = std::fs::rename(settings_path(), data_dir().join("settings.broken.json"));
            Settings::default()
        }),
        Err(_) => Settings::default(),
    }
}

/// Writes atomically: a temp file first, then a rename.
pub fn save(s: &Settings) -> std::io::Result<()> {
    write_json_atomic(&settings_path(), s)
}

pub fn write_json_atomic<T: Serialize>(path: &std::path::Path, value: &T) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(value).map_err(std::io::Error::other)?;
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_are_on_for_old_settings_files() {
        let s: Settings = serde_json::from_str(r#"{"version":1,"app":{"closeToTray":false}}"#).unwrap();
        assert!(s.photos.show);
        assert!(s.photos.hidden.is_empty());
        let s: Settings = serde_json::from_str(r#"{"photos":{"show":false,"hidden":["gpu:rtx 5060"]}}"#).unwrap();
        assert!(!s.photos.show);
        assert_eq!(s.photos.hidden, vec!["gpu:rtx 5060".to_string()]);
    }

    #[test]
    fn defaults_roundtrip_through_json() {
        let s = Settings::default();
        let text = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn partial_json_fills_defaults() {
        let s: Settings = serde_json::from_str(r##"{"tuningOn": false, "theme": {"accent": "#ff0000"}}"##).unwrap();
        assert!(!s.tuning_on);
        assert_eq!(s.theme.accent, "#ff0000");
        assert_eq!(s.theme.font, "hanken");
        assert_eq!(s.theme.skin, "akme");
        assert_eq!(s.binds.wheel.as_ref().map(|b| b.vk), Some(0x76));
        assert_eq!(s.borderless.fit.mode, "stay");
        assert!(s.borderless.games.is_empty());
        assert!(s.binds.borderless.is_none());
    }

    #[test]
    fn luna_settings_move_to_the_akme_look() {
        let s: Settings =
            serde_json::from_str(r##"{"version": 1, "tuningOn": false, "theme": {"skin": "terrain", "accent": "#9be37a"}}"##).unwrap();
        let s = upgrade(s);
        assert_eq!(s.version, VERSION);
        assert_eq!(s.theme.skin, "akme");
        assert_eq!(s.theme.accent, "#ff4d5a");
        assert!(!s.tuning_on);
        let custom: Settings = serde_json::from_str(r##"{"version": 1, "theme": {"background": "custom"}}"##).unwrap();
        assert_eq!(upgrade(custom).theme.background, "custom");
        let current: Settings = serde_json::from_str(r##"{"version": 2, "theme": {"skin": "terrain"}}"##).unwrap();
        assert_eq!(upgrade(current).theme.skin, "terrain");
    }

    #[test]
    fn old_rust_tool_settings_still_load() {
        let s: Settings = serde_json::from_str(
            r##"{"version": 2, "profile": "rust", "nvg": {"tone": "green"}, "holo": "redBlack", "tuningOn": false,
                "binds": {"nvg": {"vk": 78, "label": "N"}, "zoom": {"vk": 90, "label": "Z"}}}"##,
        )
        .unwrap();
        assert!(!s.tuning_on);
        assert_eq!(s.binds.zoom.as_ref().map(|b| b.vk), Some(90));
    }

    /// An empty folder of its own under the temp folder, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("akme-test-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn write(path: &std::path::Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn luna_folder_is_copied_whole() {
        let root = Scratch::new("whole");
        let (old, new) = (root.0.join("Luna"), root.0.join("Akme"));
        write(&old.join("settings.json"), "{}");
        write(&old.join("game-look.json"), "[]");
        write(&old.join("cursors").join("Arrow.cur"), "cur");
        assert_eq!(copy_settings_folder(&old, &new), Moved { settings: true, whole: true });
        assert_eq!(std::fs::read_to_string(new.join("settings.json")).unwrap(), "{}");
        assert_eq!(std::fs::read_to_string(new.join("game-look.json")).unwrap(), "[]");
        assert_eq!(std::fs::read_to_string(new.join("cursors").join("Arrow.cur")).unwrap(), "cur");
        assert!(old.join("settings.json").exists());
        assert!(!new.join(PENDING).exists());
        assert_eq!(copy_settings_folder(&old, &new), Moved::default());
    }

    #[test]
    fn existing_akme_settings_are_never_replaced() {
        let root = Scratch::new("existing");
        let (old, new) = (root.0.join("Luna"), root.0.join("Akme"));
        write(&old.join("settings.json"), "luna");
        write(&new.join("settings.json"), "akme");
        assert_eq!(copy_settings_folder(&old, &new), Moved::default());
        assert_eq!(std::fs::read_to_string(new.join("settings.json")).unwrap(), "akme");
    }

    #[test]
    fn nothing_happens_without_luna() {
        let root = Scratch::new("none");
        let (old, new) = (root.0.join("Luna"), root.0.join("Akme"));
        assert_eq!(copy_settings_folder(&old, &new), Moved::default());
        assert!(!new.exists());
    }

    #[test]
    fn a_copy_cut_short_starts_again() {
        let root = Scratch::new("cut");
        let (old, new) = (root.0.join("Luna"), root.0.join("Akme"));
        write(&old.join("settings.json"), "{}");
        write(&old.join("cursors").join("Arrow.cur"), "cur");
        write(&new.join("cursors").join("Arrow.cur"), "half");
        assert_eq!(copy_settings_folder(&old, &new), Moved { settings: true, whole: true });
        assert_eq!(std::fs::read_to_string(new.join("cursors").join("Arrow.cur")).unwrap(), "cur");
        assert!(new.join("settings.json").exists());
    }

    #[test]
    fn a_file_that_cannot_be_copied_holds_luna_back_until_it_is_across() {
        let root = Scratch::new("blocked");
        let (old, new) = (root.0.join("Luna"), root.0.join("Akme"));
        write(&old.join("settings.json"), "{}");
        write(&old.join("presets.json"), "[]");
        write(&old.join("zz-blocked.json"), "x");
        // A folder where the file should land makes that one copy fail.
        std::fs::create_dir_all(new.join("zz-blocked.json")).unwrap();
        assert_eq!(copy_settings_folder(&old, &new), Moved { settings: true, whole: false });
        assert_eq!(std::fs::read_to_string(new.join("presets.json")).unwrap(), "[]");
        assert!(new.join("settings.json").exists());
        assert!(new.join(PENDING).exists());

        // Still blocked on the next start: still not whole.
        assert_eq!(copy_settings_folder(&old, &new), Moved { settings: false, whole: false });

        // Akmē changed a file meanwhile; the later start must keep that change.
        write(&new.join("presets.json"), "[1]");
        std::fs::remove_dir(new.join("zz-blocked.json")).unwrap();
        assert_eq!(copy_settings_folder(&old, &new), Moved { settings: false, whole: true });
        assert_eq!(std::fs::read_to_string(new.join("zz-blocked.json")).unwrap(), "x");
        assert_eq!(std::fs::read_to_string(new.join("presets.json")).unwrap(), "[1]");
        assert!(!new.join(PENDING).exists());
        assert_eq!(copy_settings_folder(&old, &new), Moved::default());
    }

    #[test]
    fn settings_cut_short_are_never_left_half_written() {
        let root = Scratch::new("half");
        let (old, new) = (root.0.join("Luna"), root.0.join("Akme"));
        write(&old.join("settings.json"), "{\"theme\":{\"skin\":\"terrain\"}}");
        // A folder where the ".part" file goes makes the settings copy fail.
        std::fs::create_dir_all(new.join("settings.json.part")).unwrap();
        assert_eq!(copy_settings_folder(&old, &new), Moved { settings: false, whole: false });
        assert!(!new.join("settings.json").exists());
        assert!(new.join(PENDING).exists());

        std::fs::remove_dir(new.join("settings.json.part")).unwrap();
        assert_eq!(copy_settings_folder(&old, &new), Moved { settings: true, whole: true });
        assert_eq!(std::fs::read_to_string(new.join("settings.json")).unwrap(), "{\"theme\":{\"skin\":\"terrain\"}}");
        assert!(!new.join("settings.json.part").exists());
    }

    #[test]
    fn a_marker_that_stays_never_reports_the_move_done() {
        let root = Scratch::new("stuck");
        let (old, new) = (root.0.join("Luna"), root.0.join("Akme"));
        write(&old.join("settings.json"), "{}");
        write(&new.join("settings.json"), "{}");
        // A folder in place of the marker cannot be removed as a file.
        write(&new.join(PENDING).join("keep"), "");
        assert_eq!(copy_settings_folder(&old, &new), Moved { settings: false, whole: false });
    }

    #[cfg(unix)]
    #[test]
    fn links_in_luna_folder_are_not_followed() {
        let root = Scratch::new("links");
        let (old, new, outside) = (root.0.join("Luna"), root.0.join("Akme"), root.0.join("outside"));
        write(&old.join("settings.json"), "{}");
        write(&outside.join("secret.txt"), "x");
        std::os::unix::fs::symlink(&outside, old.join("dir-link")).unwrap();
        std::os::unix::fs::symlink(outside.join("secret.txt"), old.join("file-link")).unwrap();
        assert_eq!(copy_settings_folder(&old, &new), Moved { settings: true, whole: true });
        assert!(!new.join("dir-link").exists());
        assert!(!new.join("file-link").exists());
    }

    #[test]
    fn a_pending_copy_ends_when_luna_is_gone() {
        let root = Scratch::new("gone");
        let (old, new) = (root.0.join("Luna"), root.0.join("Akme"));
        write(&new.join("settings.json"), "{}");
        write(&new.join(PENDING), "");
        assert_eq!(copy_settings_folder(&old, &new), Moved::default());
        assert!(!new.join(PENDING).exists());
    }

    #[test]
    fn skin_survives_a_round_trip() {
        let s: Settings = serde_json::from_str(r##"{"theme": {"skin": "terrain", "accent": "#9be37a"}}"##).unwrap();
        assert_eq!(s.theme.skin, "terrain");
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.theme.skin, "terrain");
        assert_eq!(back.theme.accent, "#9be37a");
    }

    #[test]
    fn game_profiles_fill_their_defaults() {
        let s: Settings =
            serde_json::from_str(r##"{"games": [{"exe": "ashfall.exe", "mode": {"width": 1920, "height": 1080, "hz": 144}}]}"##).unwrap();
        let g = &s.games[0];
        assert!(g.enabled);
        assert!(!g.potato);
        assert!(g.gamma.is_empty() && g.crosshair.is_empty());
        assert_eq!(g.mode, Some(DisplayMode { width: 1920, height: 1080, hz: 144 }));
        assert!(!s.fps.enabled);
        assert_eq!(s.fps.corner, "topLeft");
        assert!(s.fps.show_fps && s.fps.size == 100 && s.fps.background == 72);
        assert!(s.binds.fps.is_none() && s.binds.potato.is_none());
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.games, s.games);
    }

    #[test]
    fn fan_settings_fill_their_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert!(!s.fans.apply_at_startup);
        assert!(s.fans.fans.is_empty());
        let p: FanProfile = serde_json::from_str(r#"{"id":"board:0:0","mode":"curve"}"#).unwrap();
        assert_eq!(p.mode, FanMode::Curve);
        assert_eq!(p.on_failure, FanFailure::Full);
        assert_eq!(p.points.len(), 4);
        assert!(!p.allow_zero && !p.force_zero);
    }

    #[test]
    fn auto_update_is_on_for_old_settings_files() {
        // Files written before 0.3.0 have no autoUpdate key.
        let s: Settings = serde_json::from_str(r##"{"app": {"closeToTray": false}}"##).unwrap();
        assert!(s.app.auto_update);
        assert!(!s.app.close_to_tray);
        let off: Settings = serde_json::from_str(r##"{"app": {"autoUpdate": false}}"##).unwrap();
        assert!(!off.app.auto_update);
    }
}
