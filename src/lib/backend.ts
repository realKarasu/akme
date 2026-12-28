// Talks to the Rust side inside the app. In a plain browser (no Tauri) it runs a
// small demo backend so the interface can still be explored.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { AppState, Bind, CleanItem, CleanReport, CleanResult, CursorRole, CursorStatus, PackFile, DebloatItem, DebloatReport, DebloatResult, DisplayMode, Fit, GamesStatus, HardwareReport, InstalledGame, LiveReading, MonitorInfo, Page, PotatoStatus, Settings, SharePayload, TweakStatus, UpdateStatus, WindowInfo, CheckupProgress, CheckupReport, ProcessSnapshot, StartupEntry, ProgramList, UninstallOutcome, UninstallProgress, RemoveResult } from "../types";
import type { DefenderResult, FileReport, ScanHistoryEntry, VtReport } from "../types";
import type { PerfMode, PerfReport } from "../types";
import { defaultSettings } from "./defaults";
import { DEMO_REPORT, demoLive } from "./hardware";
import { decodeShare, encodeShare } from "./sharecode";
import { demoCheckup, demoPerf, demoProcesses, demoStartup } from "./pcdemo";
import { demoUninstallList, demoUninstallRemove, demoUninstallRun } from "./uninstalldemo";
import { discordDemo } from "./discordDemo";
import { diskDemo } from "./diskDemo";
import type { DiskChildren, DiskDeleteResult, DiskDrive, DiskFile, DiskMapView, DiskProgress, DiskSummary, DiskType } from "../types";
import { demoFansApply, demoFansCalibrate, demoFansRestore, demoFansStatus } from "./fansDemo";
import type { FanSettings, FansStatus, Photo, PhotoAsk } from "../types";
import type { AutoclickStatus, ShredPlan, ShredProgress, ShredRequest, ShredResult } from "../types";
import type { DiscordConversation, DiscordGuild, DiscordJob, DiscordLoginEvent, DiscordPace, DiscordProfile, DiscordRelation, RelationTask } from "../types";

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

type Unlisten = () => void;

function on<T>(event: string, cb: (payload: T) => void): Unlisten {
  if (!isTauri) {
    const handler = (e: Event) => cb((e as CustomEvent<T>).detail);
    window.addEventListener(`akme:${event}`, handler);
    return () => window.removeEventListener(`akme:${event}`, handler);
  }
  let off: (() => void) | null = null;
  let cancelled = false;
  listen<T>(event, (e) => cb(e.payload)).then((u) => {
    if (cancelled) u();
    else off = u;
  });
  return () => {
    cancelled = true;
    off?.();
  };
}

// ---------------- demo backend ----------------

const demoSwitch = (id: string, category: DebloatItem["category"], level: number, title: string, desc: string, more: Partial<DebloatItem> = {}): DebloatItem => ({
  id,
  category,
  title,
  desc,
  level,
  on: false,
  available: true,
  needsAdmin: false,
  reversible: true,
  after: "",
  ...more,
});
let demoDebloat: DebloatItem[] = [
  demoSwitch("telemetry", "privacy", 1, "Send only required diagnostic data", "Windows stops sending optional usage data to Microsoft.", { needsAdmin: true }),
  demoSwitch("advertisingId", "privacy", 1, "Turn off the advertising ID", "Apps stop using an ID to show you personal ads.", { on: true }),
  demoSwitch("activityHistory", "privacy", 2, "Stop activity history", "Windows stops keeping the list of what you opened.", { needsAdmin: true, after: "restart" }),
  demoSwitch("startSuggestions", "ads", 1, "No suggested apps in Start", "Start stops showing apps you did not install."),
  demoSwitch("lockTips", "ads", 1, "No tips on the lock screen", "The lock screen shows your picture without facts and tips."),
  demoSwitch("copilot", "ai", 2, "Turn off Copilot", "Removes the Copilot button and its key shortcut.", { after: "signout" }),
  demoSwitch("recall", "ai", 2, "Turn off Recall", "Windows stops saving snapshots of your screen.", { needsAdmin: true, after: "restart" }),
  demoSwitch("taskbarSearch", "taskbar", 2, "Hide the search box", "The taskbar keeps only your apps.", { after: "explorer" }),
  demoSwitch("widgets", "taskbar", 2, "Hide Widgets", "Removes the weather and news button.", { after: "explorer" }),
  demoSwitch("fileExt", "explorer", 2, "Show file extensions", "File names show .txt, .png and the rest.", { after: "explorer" }),
  demoSwitch("classicMenu", "explorer", 3, "Classic right-click menu", "The full menu opens at once, without Show more options.", { after: "explorer" }),
  demoSwitch("fastStartup", "system", 3, "Turn off fast startup", "Shut down really shuts the PC down.", { needsAdmin: true }),
  demoSwitch("svcTelemetry", "services", 3, "Stop the diagnostics service", "Connected User Experiences and Telemetry stops running.", { needsAdmin: true, after: "restart" }),
  demoSwitch("appClipchamp", "apps", 1, "Clipchamp", "Video editor.", { reversible: false }),
  demoSwitch("appSolitaire", "apps", 1, "Solitaire Collection", "Card games with ads.", { reversible: false }),
  demoSwitch("appNews", "apps", 2, "News", "Microsoft news app.", { reversible: false }),
  demoSwitch("appXbox", "apps", 4, "Xbox app", "Game Pass and the Xbox store.", { reversible: false }),
];
const demoDebloatReport = (): DebloatReport => ({ items: demoDebloat, admin: false, changed: demoDebloat.filter((i) => i.on && i.reversible).length });
let demoCursor = false;

const DEMO_KEY = "akme-demo-settings";
const DEMO_MONITORS: MonitorInfo[] = [
  {
    id: "\\\\.\\DISPLAY1",
    label: "Display 1",
    x: 0,
    y: 0,
    width: 2560,
    height: 1440,
    primary: true,
    gpu: "AMD Radeon RX 7800 XT",
    vendor: "amd",
    vibrance: "AMD saturation",
  },
  {
    id: "\\\\.\\DISPLAY2",
    label: "Display 2",
    x: 2560,
    y: 0,
    width: 1920,
    height: 1080,
    primary: false,
    gpu: "AMD Radeon RX 7800 XT",
    vendor: "amd",
    vibrance: "AMD saturation",
  },
];
const demoTweaks: Record<string, boolean> = {};
const DEMO_MODES: Record<string, DisplayMode[]> = {
  big: [2560, 1920, 1600, 1280].flatMap((w) => {
    const h = Math.round((w * 9) / 16);
    return [165, 144, 120, 60].map((hz) => ({ width: w, height: h, hz }));
  }),
  small: [1920, 1600, 1280].flatMap((w) => {
    const h = Math.round((w * 9) / 16);
    return [240, 144, 60].map((hz) => ({ width: w, height: h, hz }));
  }),
};
const POTATO_OFF: PotatoStatus = { on: false, manual: false, game: null, tweaks: [], slowed: 0, boosted: null };
let demoPotato: PotatoStatus = POTATO_OFF;
let demoWindows: WindowInfo[] = [
  { id: 101, title: "Ashfall Frontier", exe: "ashfall.exe", width: 2560, height: 1440, borderless: false, framed: true },
  { id: 102, title: "Voice chat", exe: "voicechat.exe", width: 1280, height: 760, borderless: false, framed: true },
  { id: 103, title: "notes.txt - Notepad", exe: "notepad.exe", width: 900, height: 620, borderless: false, framed: true },
];
const demoSet = (id: number, borderless: boolean) => {
  demoWindows = demoWindows.map((w) => (w.id === id ? { ...w, borderless, framed: !borderless } : w));
  return demoWindows;
};
const MB = 1024 * 1024;
const demoItem = (id: string, group: CleanItem["group"], title: string, desc: string, mb: number, files: number, extra: Partial<CleanItem> = {}): CleanItem => ({
  id,
  group,
  title,
  desc,
  bytes: Math.round(mb * MB),
  files,
  suggested: true,
  needsAdmin: false,
  open: null,
  ...extra,
});
let demoClean: CleanItem[] = [
  demoItem("temp", "system", "Temporary files", "Files programs leave in your temp folder. Only those older than a day go.", 4605, 33793),
  demoItem("windowsTemp", "system", "Windows temporary files", "The temp folder Windows and installers use. Only files older than a day go.", 0, 0, { needsAdmin: true }),
  demoItem("crashReports", "system", "Crash dumps and error reports", "Copies of memory and reports kept after a program or game crashed.", 139, 10),
  demoItem("updateCache", "system", "Windows Update downloads", "Update files already installed. Windows downloads again whatever it still needs.", 189, 18, { needsAdmin: true }),
  demoItem("thumbnails", "system", "Thumbnail cache", "Small previews of pictures and videos. Windows draws them again, folders open a bit slower at first.", 73, 30, { suggested: false }),
  demoItem("recycleBin", "system", "Recycle Bin", "Everything you deleted. It cannot be brought back after this.", 312, 41, { suggested: false }),
  demoItem("chrome", "browsers", "Chrome", "Cached pages and pictures. History, passwords and cookies stay.", 23, 131),
  demoItem("firefox", "browsers", "Firefox", "Cached pages and pictures. History, passwords and cookies stay.", 1054, 6605, { open: "Firefox" }),
  demoItem("discord", "apps", "Discord", "Cached pictures, emojis and videos from your chats.", 455, 4764, { open: "Discord" }),
  demoItem("steam", "apps", "Steam", "Store and library page cache, old logs and crash dumps. Games and saves stay.", 523, 4818),
  demoItem("spotify", "apps", "Spotify", "Songs kept to play them faster. Downloads for offline listening stay.", 599, 1016),
  demoItem("shaders", "apps", "Graphics card shader cache", "Shaders games build on your graphics card. They are rebuilt on the next launch, which can stutter for a few minutes. Worth it after a driver update.", 529, 889, { suggested: false }),
  demoItem("devCaches", "dev", "Package caches", "Downloads kept by npm, Yarn, pip, NuGet, Cargo and Go. Projects keep working, the next install downloads again.", 2898, 24639, { suggested: false }),
];
let demoBackground: string | null = null;

function demoLoad(): Settings {
  try {
    const raw = localStorage.getItem(DEMO_KEY);
    if (raw) return JSON.parse(raw) as Settings;
  } catch {
    /* ignore */
  }
  const s = defaultSettings();
  s.selectedMonitor = DEMO_MONITORS[0].id;
  return s;
}

function demoSave(s: Settings) {
  try {
    localStorage.setItem(DEMO_KEY, JSON.stringify(s));
  } catch {
    /* storage full or blocked */
  }
}

const TWEAK_IDS = [
  "power",
  "gameMode",
  "gameDvr",
  "flipModel",
  "mouseAccel",
  "stickyKeys",
  "notifications",
  "backgroundApps",
  "transparency",
  "animations",
];

function demoTweakStatus(): TweakStatus[] {
  return TWEAK_IDS.map((id) => ({ id, on: !!demoTweaks[id], available: true, backedUp: !!demoTweaks[id] }));
}

const DOM_KEYS: Record<string, [number, string]> = {
  Escape: [0x1b, "Esc"],
  Space: [0x20, "Space"],
  Tab: [0x09, "Tab"],
  CapsLock: [0x14, "Caps Lock"],
  ShiftLeft: [0xa0, "Shift"],
  ShiftRight: [0xa1, "Right Shift"],
  ControlLeft: [0xa2, "Ctrl"],
  ControlRight: [0xa3, "Right Ctrl"],
  AltLeft: [0xa4, "Alt"],
  AltRight: [0xa5, "Right Alt"],
};

function demoRecord(): Promise<void> {
  const finish = (b: Bind | null) => {
    window.removeEventListener("keydown", onKey, true);
    window.removeEventListener("mousedown", onMouse, true);
    window.dispatchEvent(new CustomEvent("akme:bind-recorded", { detail: b }));
  };
  const onKey = (e: KeyboardEvent) => {
    e.preventDefault();
    const fixed = DOM_KEYS[e.code];
    if (fixed) return finish(fixed[0] === 0x1b ? null : { vk: fixed[0], label: fixed[1] });
    const label = /^F\d+$/.test(e.key) ? e.key : e.key.length === 1 ? e.key.toUpperCase() : e.code;
    finish({ vk: e.keyCode, label });
  };
  const onMouse = (e: MouseEvent) => {
    const map = [1, 4, 2, 5, 6];
    // Left clicks are clicks in the page itself (same rule as the app).
    if (e.button === 0) return;
    e.preventDefault();
    finish({ vk: map[e.button] ?? 1, label: `Mouse ${[1, 3, 2, 4, 5][e.button] ?? 1}` });
  };
  // Start listening after the click that started recording has finished.
  setTimeout(() => {
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("mousedown", onMouse, true);
  }, 150);
  return Promise.resolve();
}

// ---------------- the API ----------------

export const IDLE_UPDATE: UpdateStatus = {
  state: "idle",
  version: null,
  notes: null,
  progress: 0,
  error: null,
  checkedAt: null,
};

export const api = {
  async getState(): Promise<AppState> {
    if (isTauri) return invoke<AppState>("get_state");
    return {
      settings: demoLoad(),
      monitors: DEMO_MONITORS,
      driverVibrance: true,
      magnifier: true,
      gammaStrength: {},
      version: "0.9.14",
      dataDir: "%APPDATA%\\Akme",
      autostart: false,
      update: IDLE_UPDATE,
      platform: "windows",
      optimizer: true,
      note: null,
      startPage: null,
    };
  },
  async setSettings(s: Settings): Promise<Record<string, number>> {
    if (isTauri) return invoke("set_settings", { settings: s });
    demoSave(s);
    return {};
  },
  async resetDisplay(current: Settings): Promise<Settings> {
    if (isTauri) return invoke<Settings>("reset_display");
    const s: Settings = {
      ...current,
      tones: {},
      activeGamma: {},
      color: { hue: 0, saturation: 100, vibrance: 100 },
      activeColor: "",
    };
    demoSave(s);
    return s;
  },
  startBindRecord: (): Promise<void> => (isTauri ? invoke("start_bind_record") : demoRecord()),
  cancelBindRecord: (): Promise<void> => (isTauri ? invoke("cancel_bind_record") : Promise.resolve()),
  onBindRecorded: (cb: (b: Bind | null) => void) => on<Bind | null>("bind-recorded", cb),
  onSettingsChanged: (cb: (s: Settings) => void) => on<Settings>("settings-changed", cb),
  onMonitorsChanged: (cb: (m: MonitorInfo[]) => void) => on<MonitorInfo[]>("monitors-changed", cb),

  async optimizerStatus(): Promise<TweakStatus[]> {
    if (isTauri) return invoke("optimizer_status");
    return demoTweakStatus();
  },
  async optimizerSet(id: string, value: boolean): Promise<TweakStatus[]> {
    if (isTauri) return invoke("optimizer_set", { id, on: value });
    demoTweaks[id] = value;
    return demoTweakStatus();
  },
  async optimizerAll(): Promise<{ errors: string[]; status: TweakStatus[] }> {
    if (isTauri) return invoke("optimizer_all");
    TWEAK_IDS.forEach((id) => (demoTweaks[id] = true));
    return { errors: [], status: demoTweakStatus() };
  },
  async optimizerUndoAll(): Promise<{ errors: string[]; status: TweakStatus[] }> {
    if (isTauri) return invoke("optimizer_undo_all");
    TWEAK_IDS.forEach((id) => (demoTweaks[id] = false));
    return { errors: [], status: demoTweakStatus() };
  },
  async cleanScan(): Promise<CleanReport> {
    if (isTauri) return invoke("clean_scan");
    await new Promise((r) => setTimeout(r, 900));
    return { items: demoClean.filter((i) => i.bytes > 0 || i.needsAdmin), admin: false };
  },
  async cleanRun(ids: string[]): Promise<CleanResult> {
    if (isTauri) return invoke("clean_run", { ids });
    let freedBytes = 0;
    let files = 0;
    demoClean = demoClean.map((i) => {
      if (!ids.includes(i.id) || i.needsAdmin) return i;
      const kept = i.open ? Math.round(i.files * 0.1) : 0;
      freedBytes += i.bytes * (1 - kept / Math.max(1, i.files));
      files += i.files - kept;
      return { ...i, bytes: i.bytes * (kept / Math.max(1, i.files)), files: kept };
    });
    return { freedBytes: Math.round(freedBytes), files, skipped: 0 };
  },
  /** Every Debloat switch and whether it is on. Listing the installed apps takes a moment. */
  async debloatStatus(): Promise<DebloatReport> {
    if (isTauri) return invoke("debloat_status");
    await new Promise((r) => setTimeout(r, 500));
    return demoDebloatReport();
  },
  async debloatApply(on: string[], off: string[], restorePoint: boolean): Promise<DebloatResult> {
    if (isTauri) return invoke("debloat_apply", { on, off, restorePoint });
    demoDebloat = demoDebloat
      .map((i) => (i.needsAdmin ? i : on.includes(i.id) ? { ...i, on: true } : off.includes(i.id) ? { ...i, on: false } : i))
      .map((i) => (i.category === "apps" && i.on ? { ...i, available: false } : i));
    const locked = demoDebloat.filter((i) => i.needsAdmin && on.includes(i.id));
    return { errors: locked.map((i) => `${i.title}: needs administrator.`), report: demoDebloatReport() };
  },
  async debloatUndoAll(): Promise<DebloatResult> {
    if (isTauri) return invoke("debloat_undo_all");
    demoDebloat = demoDebloat.map((i) => (i.reversible ? { ...i, on: false } : i));
    return { errors: [], report: demoDebloatReport() };
  },
  async restartExplorer(): Promise<void> {
    if (isTauri) return invoke("restart_explorer");
  },
  async cursorStatus(): Promise<CursorStatus> {
    if (isTauri) return invoke("cursor_status");
    return { applied: demoCursor, pack: null };
  },
  /** Makes the drawn pointers the Windows ones. `size` is the pointer size in pixels. */
  async cursorApply(roles: CursorRole[], size: number): Promise<CursorStatus> {
    if (isTauri) return invoke("cursor_apply", { roles, size });
    demoCursor = true;
    return { applied: true, pack: null };
  },
  /** Makes a downloaded pointer pack the Windows pointer. `folder` names it when the pack does not. */
  async cursorImport(folder: string, files: PackFile[]): Promise<CursorStatus> {
    if (isTauri) return invoke("cursor_import", { folder, files });
    demoCursor = true;
    return { applied: true, pack: folder };
  },
  async cursorReset(): Promise<CursorStatus> {
    if (isTauri) return invoke("cursor_reset");
    demoCursor = false;
    return { applied: false, pack: null };
  },
  /** Starts Akmē again as administrator, then closes this copy. */
  /** macOS: opens Privacy & Security > Full Disk Access in System Settings. */
  async openFullDiskAccess(): Promise<void> {
    if (isTauri) return invoke("open_full_disk_access");
  },
  async restartAdmin(page: Page): Promise<void> {
    if (isTauri) return invoke("restart_admin", { page });
  },
  /** What is inside the PC: processor, motherboard, memory and graphics cards. */
  async hardwareReport(): Promise<HardwareReport> {
    if (isTauri) return invoke("hardware_report");
    return DEMO_REPORT;
  },
  /** One reading of the live values. The first call opens the counters, hardwareStop closes them. */
  async hardwareLive(): Promise<LiveReading> {
    if (isTauri) return invoke("hardware_live");
    return demoLive();
  },
  async hardwareStop(): Promise<void> {
    if (isTauri) return invoke("hardware_stop");
  },
  /** Installs the PawnIO driver shipped with Akmē. Windows asks first unless Akmē is administrator. */
  async hardwareInstallPawnio(): Promise<void> {
    if (isTauri) return invoke("hardware_install_pawnio");
  },
  /** The product photo of one part: looked up online once by its model name, then kept on disk. The demo has none. */
  async hardwarePhoto(ask: PhotoAsk): Promise<Photo> {
    if (isTauri) return invoke("hardware_photo", { ask });
    return { key: `${ask.kind}:${ask.model.toLowerCase()}`, dataUrl: null, source: null };
  },
  /** Deletes the saved photos, so they are looked up again. */
  async hardwarePhotosForget(): Promise<void> {
    if (isTauri) return invoke("hardware_photos_forget");
  },
  /** Fans, temperatures and the saved settings. The first call opens the chips and the cards. */
  async fansStatus(): Promise<FansStatus> {
    if (isTauri) return invoke("fans_status");
    return demoFansStatus();
  },
  /** Saves the fan settings and lets them drive the fans. */
  async fansApply(settings: FanSettings): Promise<FansStatus> {
    if (isTauri) return invoke("fans_apply", { settings });
    return demoFansApply(settings);
  },
  /** Every fan back to the motherboard and the drivers. */
  async fansRestoreAll(): Promise<void> {
    if (isTauri) return invoke("fans_restore_all");
    demoFansRestore();
  },
  /** Runs one fan through a few speeds and records its RPM at each. */
  async fansCalibrate(id: string): Promise<void> {
    if (isTauri) return invoke("fans_calibrate", { id });
    demoFansCalibrate(id);
  },
  /** The page closed: the chips close too unless a fan is still driven. */
  async fansStop(): Promise<void> {
    if (isTauri) return invoke("fans_stop");
  },
  async borderlessWindows(): Promise<WindowInfo[]> {
    if (isTauri) return invoke("borderless_windows");
    return demoWindows;
  },
  async borderlessApply(id: number, fit: Fit): Promise<WindowInfo[]> {
    if (isTauri) return invoke("borderless_apply", { id, fit });
    return demoSet(id, true);
  },
  async borderlessRestore(id: number): Promise<WindowInfo[]> {
    if (isTauri) return invoke("borderless_restore", { id });
    return demoSet(id, false);
  },
  async displayModes(monitor: string): Promise<DisplayMode[]> {
    if (isTauri) return invoke("display_modes", { monitor });
    return monitor.endsWith("2") ? DEMO_MODES.small : DEMO_MODES.big;
  },
  /** Games the stores installed on this PC (Steam, Epic and GOG). */
  async installedGames(): Promise<InstalledGame[]> {
    if (isTauri) return invoke("installed_games");
    return [
      { name: "Ashfall Frontier", exe: "Ashfall-Win64-Shipping.exe", store: "Steam" },
      { name: "Harbor Lights", exe: "harborlights.exe", store: "Epic" },
      { name: "Old Keep", exe: "oldkeep.exe", store: "GOG" },
    ];
  },
  async gamesStatus(): Promise<GamesStatus> {
    if (isTauri) return invoke("games_status");
    return { active: null, potato: demoPotato, fps: null };
  },
  async potatoSet(on: boolean): Promise<GamesStatus> {
    if (isTauri) return invoke("potato_set", { on });
    demoPotato = on ? { on: true, manual: true, game: null, tweaks: ["power", "gameMode", "transparency"], slowed: 14, boosted: "ashfall.exe" } : POTATO_OFF;
    return { active: null, potato: demoPotato, fps: null };
  },
  /** A game with a profile started or closed, or Potato Mode changed. */
  onGameChanged: (cb: (s: GamesStatus) => void) => on<GamesStatus>("game-changed", cb),
  onGameError: (cb: (e: string) => void) => on<string>("game-error", cb),
  /** The FPS counter: "running", "needsAdmin", "error" or "off". */
  onFpsState: (cb: (state: string) => void) => on<string>("fps-state", cb),
  /** The borderless key was used in game; carries the reason when it did nothing. */
  onBorderlessChanged: (cb: (error: string | null) => void) => on<string | null>("borderless-changed", cb),
  async shareEncode(p: SharePayload): Promise<string> {
    if (isTauri) return invoke("share_encode", { payload: p });
    return encodeShare(p);
  },
  async shareDecode(code: string): Promise<SharePayload> {
    if (isTauri) return invoke("share_decode", { code });
    return decodeShare(code);
  },
  async setAutostart(value: boolean): Promise<boolean> {
    if (isTauri) return invoke("set_autostart", { on: value });
    return value;
  },
  async getBackground(): Promise<string | null> {
    if (isTauri) return invoke("get_background");
    return demoBackground;
  },
  async setBackground(data: string | null): Promise<void> {
    if (isTauri) return invoke("set_background", { data });
    demoBackground = data;
  },
  async openDataDir(): Promise<void> {
    if (isTauri) return invoke("open_data_dir");
  },
  async quit(): Promise<void> {
    if (isTauri) return invoke("quit_app");
  },
  async updateCheck(): Promise<UpdateStatus> {
    if (isTauri) return invoke("update_check");
    return { ...IDLE_UPDATE, state: "latest", checkedAt: Math.floor(Date.now() / 1000) };
  },
  async updateInstall(): Promise<void> {
    if (isTauri) return invoke("update_install");
  },
  onUpdateStatus: (cb: (u: UpdateStatus) => void) => on<UpdateStatus>("update-status", cb),
  // Processes and Checkup (PC section).
  async processesSnapshot(): Promise<ProcessSnapshot> {
    if (isTauri) return invoke("processes_snapshot");
    return demoProcesses();
  },
  /** Ends every copy in `pids` that still runs the file `key`. Gives how many ended. */
  async processEnd(key: string, pids: number[]): Promise<number> {
    if (isTauri) return invoke("process_end", { key, pids });
    return pids.length;
  },
  async processReveal(path: string): Promise<void> {
    if (isTauri) return invoke("process_reveal", { path });
  },
  async startupList(): Promise<StartupEntry[]> {
    if (isTauri) return invoke("startup_list");
    return demoStartup();
  },
  /** Progress arrives on onCheckupProgress while it runs. */
  async checkupRun(): Promise<CheckupReport> {
    if (isTauri) return invoke("checkup_run");
    return demoCheckup((p) => window.dispatchEvent(new CustomEvent("akme:checkup-progress", { detail: p })));
  },
  onCheckupProgress: (cb: (p: CheckupProgress) => void) => on<CheckupProgress>("checkup-progress", cb),
  /** Progress arrives on onPerfProgress while it runs. */
  async perfRun(mode: PerfMode): Promise<PerfReport> {
    if (isTauri) return invoke("perf_run", { mode });
    return demoPerf(mode, (p) => window.dispatchEvent(new CustomEvent("akme:perf-progress", { detail: p })));
  },
  async perfCancel(): Promise<void> {
    if (isTauri) return invoke("perf_cancel");
  },
  /** Writes the report to Downloads and gives the file path. */
  async perfSave(json: string, stamp: string): Promise<string> {
    if (isTauri) return invoke("perf_save", { json, stamp });
    return `Downloads\akme-perf-${stamp}.json`;
  },
  onPerfProgress: (cb: (p: CheckupProgress) => void) => on<CheckupProgress>("perf-progress", cb),

  // Uninstaller. Leftovers are deleted by id, out of the last scan Rust kept, never by path.
  async uninstallList(): Promise<ProgramList> {
    if (isTauri) return invoke("uninstall_list");
    return demoUninstallList();
  },
  /** Progress arrives on onUninstallProgress while it runs. */
  async uninstallRun(id: string, restorePoint: boolean, quiet: boolean, force: boolean): Promise<UninstallOutcome> {
    if (isTauri) return invoke("uninstall_run", { id, restorePoint, quiet, force });
    return demoUninstallRun(id, force, (p) => window.dispatchEvent(new CustomEvent("akme:uninstall-progress", { detail: p })));
  },
  async uninstallRemove(ids: string[]): Promise<RemoveResult> {
    if (isTauri) return invoke("uninstall_remove", { ids });
    return demoUninstallRemove(ids);
  },
  onUninstallProgress: (cb: (p: UninstallProgress) => void) => on<UninstallProgress>("uninstall-progress", cb),

  // Virus scan. Files go to Rust by path, never as data; the VirusTotal key never comes back.
  async scanPick(): Promise<string | null> {
    if (isTauri) return invoke("scan_pick");
    return null;
  },
  async scanFile(path: string): Promise<FileReport> {
    if (isTauri) return invoke("scan_file", { path });
    return { ...DEMO_SCAN, path, name: path.split(/[\\/]/).pop() || path };
  },
  async scanDefender(path: string, sha256: string): Promise<DefenderResult> {
    if (isTauri) return invoke("scan_defender", { path, sha256 });
    return { state: "clean", threats: [], detail: null };
  },
  async scanKeyStatus(): Promise<boolean> {
    if (isTauri) return invoke("scan_key_status");
    return demoScanKey;
  },
  async scanKeySave(key: string): Promise<void> {
    if (isTauri) return invoke("scan_key_save", { key });
    demoScanKey = true;
  },
  async scanKeyRemove(): Promise<void> {
    if (isTauri) return invoke("scan_key_remove");
    demoScanKey = false;
  },
  /** What VirusTotal knows about the hash; null when it never saw the file. */
  async scanVtLookup(sha256: string, name: string): Promise<VtReport | null> {
    if (isTauri) return invoke("scan_vt_lookup", { sha256, name });
    return null;
  },
  /** Sends the file itself. Only after the user confirmed. */
  async scanVtUpload(path: string, sha256: string): Promise<VtReport> {
    if (isTauri) return invoke("scan_vt_upload", { path, sha256 });
    throw new Error("Uploading only works in the app.");
  },
  async scanVtCancel(): Promise<void> {
    if (isTauri) return invoke("scan_vt_cancel");
  },
  async scanHistory(): Promise<ScanHistoryEntry[]> {
    if (isTauri) return invoke("scan_history");
    return [];
  },
  async scanHistoryClear(): Promise<void> {
    if (isTauri) return invoke("scan_history_clear");
  },
  /** Opens VirusTotal in the browser: the key page, or a file's report. */
  async scanOpen(target: "key" | "report", sha256?: string): Promise<void> {
    if (isTauri) return invoke("scan_open", { target, sha256: sha256 ?? null });
  },
  /** What a VirusTotal request is doing: waiting for the rate limit, uploading, analysing. */
  onScanProgress: (cb: (text: string) => void) => on<string>("scan-progress", cb),

  // ---- Discord: the token stays in Windows Credential Manager, the page never sees it again ----
  async discordSignIn(token: string): Promise<DiscordProfile> {
    if (isTauri) return invoke("discord_sign_in", { token });
    return discordDemo.signIn(token);
  },
  /** Shows a QR code to scan with the Discord app. Progress comes through onDiscordLogin. */
  async discordQrStart(): Promise<void> {
    if (isTauri) return invoke("discord_qr_start");
    return discordDemo.qrStart();
  },
  async discordQrStop(): Promise<void> {
    if (isTauri) return invoke("discord_qr_stop");
    return discordDemo.qrStop();
  },
  /** Opens Discord's own sign-in page in a private window. The result comes through onDiscordLogin. */
  async discordWebSignIn(): Promise<void> {
    if (isTauri) return invoke("discord_web_sign_in");
    return discordDemo.webSignIn();
  },
  onDiscordLogin: (cb: (e: DiscordLoginEvent) => void) => on<DiscordLoginEvent>("discord-login", cb),
  async discordSignOut(): Promise<void> {
    if (isTauri) return invoke("discord_sign_out");
    return discordDemo.signOut();
  },
  /** The signed-in account, or null when no token is kept. */
  async discordProfile(): Promise<DiscordProfile | null> {
    if (isTauri) return invoke("discord_profile");
    return discordDemo.profile();
  },
  async discordSetPresence(status: string, text: string, emoji: string): Promise<DiscordProfile> {
    if (isTauri) return invoke("discord_set_presence", { status, text, emoji });
    return discordDemo.setPresence(status, text, emoji);
  },
  async discordSetName(name: string): Promise<DiscordProfile> {
    if (isTauri) return invoke("discord_set_name", { name });
    return discordDemo.setName(name);
  },
  async discordSetBio(bio: string): Promise<DiscordProfile> {
    if (isTauri) return invoke("discord_set_bio", { bio });
    return discordDemo.setBio(bio);
  },
  /** data is a data:image/...;base64 URI. */
  async discordSetAvatar(data: string): Promise<DiscordProfile> {
    if (isTauri) return invoke("discord_set_avatar", { data });
    return discordDemo.setAvatar(data);
  },
  async discordRelations(): Promise<DiscordRelation[]> {
    if (isTauri) return invoke("discord_relations");
    return discordDemo.relations();
  },
  async discordGuilds(): Promise<DiscordGuild[]> {
    if (isTauri) return invoke("discord_guilds");
    return discordDemo.guilds();
  },
  async discordRelationsStart(tasks: RelationTask[], pace: DiscordPace): Promise<void> {
    if (isTauri) return invoke("discord_relations_start", { tasks, pace });
    return discordDemo.relationsStart(tasks, pace);
  },
  async discordConversations(): Promise<DiscordConversation[]> {
    if (isTauri) return invoke("discord_conversations");
    return discordDemo.conversations();
  },
  /** Counts the user's own messages in a channel. Dates are milliseconds since 1970. */
  async discordScanStart(channel: string, after: number | null, before: number | null): Promise<void> {
    if (isTauri) return invoke("discord_scan_start", { channel, after, before });
    return discordDemo.scanStart(channel, after, before);
  },
  /** Deletes what the last count found in this channel. */
  async discordDeleteStart(channel: string, pace: DiscordPace): Promise<void> {
    if (isTauri) return invoke("discord_delete_start", { channel, pace });
    return discordDemo.deleteStart(channel, pace);
  },
  async discordJobControl(slot: DiscordJob["slot"], action: "pause" | "resume" | "stop"): Promise<void> {
    if (isTauri) return invoke("discord_job_control", { slot, action });
    return discordDemo.control(slot, action);
  },
  async discordJobs(): Promise<DiscordJob[]> {
    if (isTauri) return invoke("discord_jobs");
    return discordDemo.jobs();
  },
  onDiscordJob: (cb: (j: DiscordJob) => void) => on<DiscordJob>("discord-job", cb),

  // ---------------- disk space ----------------
  async diskDrives(): Promise<DiskDrive[]> {
    if (isTauri) return invoke("disk_drives");
    return diskDemo.drives();
  },
  /** The folder picker. Null when the user closes it. */
  async diskPickFolder(): Promise<string | null> {
    if (isTauri) return invoke("disk_pick_folder");
    return diskDemo.pickFolder();
  },
  /** Scans a drive or folder; progress comes through onDiskProgress. */
  async diskScan(path: string): Promise<DiskSummary> {
    if (isTauri) return invoke("disk_scan", { path });
    return diskDemo.scan(path);
  },
  async diskCancel(): Promise<void> {
    if (isTauri) return invoke("disk_cancel");
    return diskDemo.cancel();
  },
  async diskChildren(scan: number, id: number): Promise<DiskChildren> {
    if (isTauri) return invoke("disk_children", { scan, id });
    return diskDemo.children(scan, id);
  },
  async diskMap(scan: number, id: number): Promise<DiskMapView> {
    if (isTauri) return invoke("disk_map", { scan, id });
    return diskDemo.map(scan, id);
  },
  async diskLargest(scan: number): Promise<DiskFile[]> {
    if (isTauri) return invoke("disk_largest", { scan });
    return diskDemo.largest(scan);
  },
  async diskTypes(scan: number): Promise<DiskType[]> {
    if (isTauri) return invoke("disk_types", { scan });
    return diskDemo.types(scan);
  },
  async diskReveal(scan: number, id: number): Promise<void> {
    if (isTauri) return invoke("disk_reveal", { scan, id });
    return diskDemo.reveal(scan, id);
  },
  /** Sends the item to the Recycle Bin. */
  async diskDelete(scan: number, id: number): Promise<DiskDeleteResult> {
    if (isTauri) return invoke("disk_delete", { scan, id });
    return diskDemo.remove(scan, id);
  },
  onDiskProgress: (cb: (p: DiskProgress) => void) => on<DiskProgress>("disk-progress", cb),

  // ---------------- auto clicker ----------------
  async autoclickStatus(): Promise<AutoclickStatus> {
    if (isTauri) return invoke("autoclick_status");
    return demoAutoclickStatus;
  },
  async autoclickSet(on_: boolean, delayMs = 0): Promise<AutoclickStatus> {
    if (isTauri) return invoke("autoclick_set", { on: on_, delayMs });
    return demoAutoclickToggle(on_);
  },
  async autoclickCursor(): Promise<[number, number]> {
    if (isTauri) return invoke("autoclick_cursor");
    return [1280, 720];
  },
  onAutoclickStatus: (cb: (s: AutoclickStatus) => void) => on<AutoclickStatus>("autoclick-status", cb),

  // ---------------- file shredder ----------------
  async shredPickFiles(): Promise<string[]> {
    if (isTauri) return invoke("shred_pick_files");
    return [rDemoPath("Confidential-Report-2026.pdf"), rDemoPath("portable-loader.exe")];
  },
  async shredPickFolder(): Promise<string | null> {
    if (isTauri) return invoke("shred_pick_folder");
    return rDemoPath("OldVault");
  },
  async shredInspect(paths: string[]): Promise<ShredPlan> {
    if (isTauri) return invoke("shred_inspect", { paths });
    return demoShredInspect(paths);
  },
  async shredRun(request: ShredRequest): Promise<ShredResult> {
    if (isTauri) return invoke("shred_run", { request });
    return demoShredRun(request);
  },
  onShredProgress: (cb: (p: ShredProgress) => void) => on<ShredProgress>("shred-progress", cb),
};

let demoAutoclickTimer: number | null = null;
let demoAutoclickStatus: AutoclickStatus = { active: false, held: false, countdownMs: 0, clicks: 0, cps: 0 };

function demoAutoclickToggle(on_: boolean): AutoclickStatus {
  if (demoAutoclickTimer !== null) {
    window.clearInterval(demoAutoclickTimer);
    demoAutoclickTimer = null;
  }
  if (!on_) {
    demoAutoclickStatus = { ...demoAutoclickStatus, active: false, held: false, countdownMs: 0, cps: 0 };
    window.dispatchEvent(new CustomEvent("akme:autoclick-status", { detail: demoAutoclickStatus }));
    return demoAutoclickStatus;
  }
  const s = demoLoad().autoclick;
  const cps = Math.round((1000 / Math.max(1, s.intervalMs)) * 10) / 10;
  demoAutoclickStatus = { active: true, held: false, countdownMs: 0, clicks: 0, cps };
  demoAutoclickTimer = window.setInterval(() => {
    demoAutoclickStatus = { ...demoAutoclickStatus, clicks: demoAutoclickStatus.clicks + Math.max(1, Math.round(cps / 5)) };
    window.dispatchEvent(new CustomEvent("akme:autoclick-status", { detail: demoAutoclickStatus }));
  }, 200);
  window.dispatchEvent(new CustomEvent("akme:autoclick-status", { detail: demoAutoclickStatus }));
  return demoAutoclickStatus;
}

const rDemoPath = (leaf: string) => `C:\\Users\\You\\Desktop\\${leaf}`;

function demoShredInspect(paths: string[]): ShredPlan {
  const uniq = [...new Set(paths)];
  const targets = uniq.map((p) => {
    const name = p.split(/[\\/]/).pop() || p;
    const isDir = !name.includes(".");
    return {
      path: p,
      name,
      isDir,
      bytes: isDir ? 18_420_000 : name.endsWith(".exe") ? 2_410_496 : 1_845_120,
      files: isDir ? 24 : 1,
      streams: name.endsWith(".exe") || name.endsWith(".pdf") ? 1 : 0,
    };
  });
  return { targets, rejected: [] };
}

async function demoShredRun(req: ShredRequest): Promise<ShredResult> {
  const totalPasses = req.method === "quick" ? 1 : req.method === "standard" ? 3 : 7;
  const plan = demoShredInspect(req.paths);
  const totalFiles = plan.targets.reduce((n, t) => n + t.files, 0);
  for (let pass = 1; pass <= totalPasses; pass++) {
    window.dispatchEvent(
      new CustomEvent("akme:shred-progress", {
        detail: {
          stage: "overwrite",
          label: `Overwriting files (pass ${pass}/${totalPasses})...`,
          pass,
          totalPasses,
          doneFiles: Math.min(totalFiles, pass),
          totalFiles,
        },
      }),
    );
    await new Promise((r) => setTimeout(r, 180));
  }
  return {
    filesShredded: totalFiles,
    foldersRemoved: plan.targets.filter((t) => t.isDir).length,
    bytesWiped: plan.targets.reduce((n, t) => n + t.bytes, 0),
    streamsWiped: plan.targets.reduce((n, t) => n + t.streams, 0),
    errors: [],
  };
}

let demoScanKey = false;
const DEMO_SCAN: FileReport = {
  path: "",
  name: "",
  size: 360448,
  kind: "Windows program (PE)",
  md5: "d41d8cd98f00b204e9800998ecf8427e",
  sha1: "da39a3ee5e6b4b0d3255bfef95601890afd80709",
  sha256: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
  entropy: 6.1,
  pe: {
    machine: "x64",
    bits: 64,
    timestamp: 1700000000,
    dll: false,
    driver: false,
    dotnet: false,
    subsystem: "Windows GUI",
    sections: [{ name: ".text", virtualSize: 200000, rawSize: 200704, entropy: 6.3, executable: true, writable: false }],
    importDlls: ["KERNEL32.dll", "USER32.dll"],
    importFunctions: 120,
    embeddedSignature: false,
    packed: null,
  },
  signature: { status: "none", signer: null, catalog: false, note: null },
};

export async function windowAction(action: "minimize" | "maximize" | "close") {
  if (!isTauri) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  const w = getCurrentWindow();
  if (action === "minimize") await w.minimize();
  else if (action === "maximize") await w.toggleMaximize();
  else await w.close();
}

export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return "Something went wrong.";
}
