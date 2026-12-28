// Shapes shared with the Rust side (serde camelCase).

export interface Tone {
  gamma: number;
  brightness: number;
  contrast: number;
  red: number;
  green: number;
  blue: number;
}

export interface ColorParams {
  hue: number;
  saturation: number;
  vibrance: number;
}

export interface Bind {
  vk: number;
  label: string;
}

export interface Binds {
  zoom: Bind | null;
  tuning: Bind | null;
  color: (Bind | null)[];
  wheel: Bind | null;
  borderless: Bind | null;
  fps: Bind | null;
  potato: Bind | null;
  autoclick: Bind | null;
}

export type ClickButton = "left" | "right" | "middle";
export type ClickAction = "single" | "double";
export type ClickTrigger = "toggle" | "hold";
export type ClickLocation = "cursor" | "fixed";

export interface AutoclickSettings {
  button: ClickButton;
  action: ClickAction;
  trigger: ClickTrigger;
  intervalMs: number;
  jitterMs: number;
  holdMs: number;
  limit: number;
  location: ClickLocation;
  x: number;
  y: number;
  skipAkme: boolean;
}

export interface AutoclickStatus {
  active: boolean;
  held: boolean;
  countdownMs: number;
  clicks: number;
  cps: number;
}

/** Where a borderless window goes. Every mode but "fill" is centred. */
export interface Fit {
  /** "fill", "keep", a ratio such as "16:9", or "custom". */
  mode: string;
  /** Monitor id, empty = the screen the window is on. */
  monitor: string;
  width: number;
  height: number;
}

export interface BorderlessGame {
  exe: string;
  name: string;
  fit: Fit;
}

/** A window of another program, as the Borderless page lists it. */
export interface WindowInfo {
  id: number;
  title: string;
  exe: string;
  width: number;
  height: number;
  borderless: boolean;
  framed: boolean;
}

export interface DisplayMode {
  width: number;
  height: number;
  hz: number;
}

/** What Akmē changes while one game runs. Empty strings mean leave it as it is. */
export interface GameProfile {
  exe: string;
  name: string;
  enabled: boolean;
  /** Monitor id for the gamma preset and the screen mode, empty = the selected screen. */
  monitor: string;
  gamma: string;
  color: string;
  /** "", "off", "on", or "slot0" to "slot7". */
  crosshair: string;
  mode: DisplayMode | null;
  /** Modes for the other screens while the game runs, set before the game's own screen. */
  otherModes: ScreenMode[];
  potato: boolean;
}

export interface ScreenMode {
  monitor: string;
  mode: DisplayMode;
}

/** A game a store installed on this PC. */
export interface InstalledGame {
  name: string;
  exe: string;
  store: string;
}

export type FpsCorner = "topLeft" | "topRight" | "bottomLeft" | "bottomRight";

export interface FpsSettings {
  enabled: boolean;
  corner: FpsCorner;
  /** Monitor id, empty = primary. */
  monitor: string;
  /** Frame time graph under the counter. */
  graph: boolean;
  /** Processor, graphics card and memory lines under the counter. */
  details: boolean;
  /** Frames per second, frame time and 1% low. Off leaves only the PC details. */
  showFps: boolean;
  /** How dark the plate behind the numbers is, 0 to 100. 0 takes it away. */
  background: number;
  /** Colour of the numbers, "#rrggbb". */
  color: string;
  /** Size in percent, 75 to 200. */
  size: number;
}

export type CursorDesign = "classic" | "sharp" | "round" | "dot";

export interface CursorSettings {
  design: CursorDesign;
  /** Fill colour, "#rrggbb". */
  color: string;
  /** Outline colour, "#rrggbb". */
  outline: string;
  /** Pointer size in pixels on a 100% screen, 32 to 128. */
  size: number;
}

export interface CursorImage {
  size: number;
  hotX: number;
  hotY: number;
  /** Base64 of size x size RGBA bytes. */
  rgba: string;
}

export interface CursorRole {
  role: string;
  images: CursorImage[];
}

export interface CursorStatus {
  /** Akmē's pointer is the one Windows shows. */
  applied: boolean;
  /** Name of the imported pack in use, null for the pointer drawn here. */
  pack: string | null;
}

/** One file of a pointer pack: its path inside the folder and its bytes in base64. */
export interface PackFile {
  path: string;
  data: string;
}

export type DebloatCategory = "privacy" | "ads" | "ai" | "taskbar" | "explorer" | "system" | "services" | "apps";

export interface DebloatItem {
  id: string;
  category: DebloatCategory;
  title: string;
  desc: string;
  /** 1 minimal, 2 recommended, 3 advanced, 4 only by hand. */
  level: number;
  /** The change is in place on this PC. */
  on: boolean;
  /** False when this PC does not have it (app not installed, service missing). */
  available: boolean;
  needsAdmin: boolean;
  /** Akmē can put it back. Removed apps come back from the Microsoft Store. */
  reversible: boolean;
  /** What makes it show: "", "explorer", "signout" or "restart". */
  after: string;
}

export interface DebloatReport {
  items: DebloatItem[];
  admin: boolean;
  /** How many changes Akmē made and can undo. */
  changed: number;
}

export interface DebloatResult {
  errors: string[];
  report: DebloatReport;
}

/** What the PC is doing. A null value could not be read on this PC. */
export interface SysReading {
  cpu: number | null;
  gpu: number | null;
  gpuTemp: number | null;
  vram: number | null;
  ram: number | null;
}

export interface PotatoStatus {
  on: boolean;
  manual: boolean;
  game: string | null;
  tweaks: string[];
  slowed: number;
  boosted: string | null;
}

export interface FpsReading {
  state: "running" | "needsAdmin" | "error";
  fps: number;
  ms: number;
  low: number;
  exe: string;
  /** Latest frame times in ms, oldest first, when the graph is on. */
  gaps: number[];
  sys: SysReading | null;
}

/** What the counter window gets: the reading and how to draw it. */
export type FpsFrame = FpsReading & { look: FpsSettings };

export interface GamesStatus {
  active: { exe: string; name: string } | null;
  potato: PotatoStatus;
  fps: FpsReading | null;
}

export interface GammaPreset {
  id: string;
  name: string;
  builtin: boolean;
  tone: Tone;
}

export interface ColorPreset {
  id: string;
  name: string;
  builtin: boolean;
  color: ColorParams;
}

export type CrosshairDesign =
  | "classic"
  | "dotcross"
  | "tee"
  | "circle"
  | "circledot"
  | "dot"
  | "chevron"
  | "xcross"
  | "brackets"
  | "ringcross";

export interface Crosshair {
  design: CrosshairDesign;
  color: string;
  ring: number;
  length: number;
  gap: number;
  thickness: number;
  dot: number;
  outline: number;
  opacity: number;
}

export interface CrosshairSettings {
  enabled: boolean;
  monitor: string;
  hotkey: boolean;
  current: Crosshair;
  slots: (Crosshair | null)[];
  slotNames: string[];
}

export interface Theme {
  background: "sky" | "nebula" | "custom";
  accent: string;
  effect: number;
  font: "hanken" | "segoe" | "bahnschrift" | "mono";
  radius: "sharp" | "soft" | "round";
  skin: Skin;
}

export type Skin =
  | "akme"
  | "akme-blue"
  | "akme-green"
  | "akme-violet"
  | "akme-amber"
  | "akme-cyan"
  | "akme-pink"
  | "akme-silver"
  | "nebula"
  | "observatoire"
  | "calibration"
  | "terrain"
  | "studio";

export interface Settings {
  version: number;
  tuningOn: boolean;
  selectedMonitor: string;
  tones: Record<string, Tone>;
  color: ColorParams;
  activeGamma: Record<string, string>;
  activeColor: string;
  zoom: { factor: number; monitor: string };
  borderless: { fit: Fit; games: BorderlessGame[] };
  games: GameProfile[];
  fps: FpsSettings;
  cursor: CursorSettings;
  binds: Binds;
  colorKeys: string[];
  wheelPresets: string[];
  gammaPresets: GammaPreset[];
  colorPresets: ColorPreset[];
  presetsSeeded: boolean;
  crosshair: CrosshairSettings;
  theme: Theme;
  app: {
    startWithWindows: boolean;
    startMinimized: boolean;
    closeToTray: boolean;
    autoUpdate: boolean;
    /** Windows: start as administrator every time. */
    runAsAdmin: boolean;
    /** Windows: install the PawnIO driver shipped with Akmē when it is missing. */
    installPawnio: boolean;
  };
  fans: FanSettings;
  photos: PhotoSettings;
  autoclick: AutoclickSettings;
}

/** Product photos on the hardware page. */
export interface PhotoSettings {
  /** Looks each part's photo up online once, by its model name only. */
  show: boolean;
  /** Photo keys the user marked as wrong. */
  hidden: string[];
}

export type PhotoKind = "board" | "cpu" | "gpu" | "ram";

/** What a photo is looked up by: the model name and, when known, the brand. Nothing else. */
export interface PhotoAsk {
  kind: PhotoKind;
  maker: string | null;
  model: string;
}

export interface Photo {
  /** The normalised name, also the id a hidden photo is remembered by. */
  key: string;
  dataUrl: string | null;
  /** The site the photo comes from. */
  source: string | null;
}

export interface MonitorInfo {
  preferredMode?: [number, number] | null;
  id: string;
  label: string;
  x: number;
  y: number;
  width: number;
  height: number;
  primary: boolean;
  /** The graphics card driving this screen, empty when Windows did not say. */
  gpu: string;
  vendor: GpuVendor;
  /** What gives this screen its vibrance: "NVIDIA digital vibrance", "AMD saturation" or "Color matrix". */
  vibrance: string;
}

export type GpuVendor = "nvidia" | "amd" | "intel" | "generic";

export interface AppState {
  settings: Settings;
  monitors: MonitorInfo[];
  /** At least one screen gets its vibrance from the graphics driver. */
  driverVibrance: boolean;
  magnifier: boolean;
  gammaStrength: Record<string, number>;
  version: string;
  dataDir: string;
  autostart: boolean;
  update: UpdateStatus;
  /** "windows", "macos" or "linux". */
  platform: string;
  /** The Windows Optimizer page exists on this system. */
  optimizer: boolean;
  /** Something the user must know or do on this system, or null. */
  note: string | null;
  /** The page to open first, after Akmē restarted itself as administrator. */
  startPage: string | null;
}

export interface UpdateStatus {
  state: "idle" | "checking" | "downloading" | "ready" | "latest" | "error";
  version: string | null;
  notes: string | null;
  /** 0 to 1 while downloading. */
  progress: number;
  error: string | null;
  /** Unix seconds of the last finished check. */
  checkedAt: number | null;
}

export interface SharePayload {
  kind: "gamma" | "color" | "crosshair";
  name: string;
  values: number[];
}

export interface TweakStatus {
  id: string;
  on: boolean;
  available: boolean;
  backedUp: boolean;
}

export type CleanGroup = "system" | "browsers" | "apps" | "dev";

/** One kind of leftover on the Clean page and how much of it there is. */
export interface CleanItem {
  id: string;
  group: CleanGroup;
  title: string;
  desc: string;
  bytes: number;
  files: number;
  /** Ticked when the page opens. */
  suggested: boolean;
  /** Only Akmē running as administrator can clean it, and it does not right now. */
  needsAdmin: boolean;
  /** Name of the open program that keeps some of these files in use. */
  open: string | null;
}

export interface CleanReport {
  items: CleanItem[];
  admin: boolean;
  /** macOS only: whether Akmē has Full Disk Access. Null elsewhere. */
  fullDiskAccess?: boolean | null;
}

export interface CleanResult {
  freedBytes: number;
  files: number;
  skipped: number;
}

export type Page =
  | "calibration"
  | "servers"
  | "display"
  | "presets"
  | "crosshair"
  | "zoom"
  | "autoclicker"
  | "borderless"
  | "games"
  | "optimizer"
  | "clean"
  | "debloat"
  | "hardware"
  | "fans"
  | "processes"
  | "checkup"
  | "perf"
  | "scan"
  | "uninstall"
  | "shredder"
  | "disk"
  | "discord"
  | "friends"
  | "messages"
  | "cursor"
  | "binds"
  | "theme"
  | "settings";

// ---------------- hardware page ----------------

export interface CacheInfo {
  level: number;
  /** "Data", "Instruction" or "Unified". */
  kind: string;
  sizeKb: number;
  count: number;
  ways: number;
  lineSize: number;
}

export interface CpuInfo {
  name: string;
  vendor: string;
  family: number;
  model: number;
  stepping: number;
  codename: string | null;
  packages: number;
  cores: number;
  threads: number;
  coreSplit: string | null;
  baseMhz: number | null;
  maxMhz: number | null;
  busMhz: number | null;
  socket: string | null;
  caches: CacheInfo[];
  instructions: string[];
}

export interface BoardInfo {
  maker: string | null;
  model: string | null;
  revision: string | null;
  systemMaker: string | null;
  systemModel: string | null;
  biosVendor: string | null;
  biosVersion: string | null;
  biosDate: string | null;
}

export interface MemoryModule {
  slot: string | null;
  bank: string | null;
  sizeMb: number;
  kind: string | null;
  speedMts: number | null;
  configuredMts: number | null;
  maker: string | null;
  partNumber: string | null;
}

export interface MemoryInfo {
  totalMb: number;
  slots: number | null;
  modules: MemoryModule[];
}

export interface GpuInfo {
  index: number;
  name: string;
  vendor: string;
  vendorId: number;
  deviceId: number;
  subsysId: number;
  revision: number;
  vramMb: number;
  sharedMb: number;
  driverVersion: string | null;
  driverDate: string | null;
  driverProvider: string | null;
  location: string | null;
  pciBus: number | null;
  link: string | null;
  maxLink: string | null;
  /** The graphics part of the processor, not a card. */
  integrated: boolean;
  luid: string;
}

export interface HardwareReport {
  cpu: CpuInfo;
  board: BoardInfo;
  memory: MemoryInfo;
  gpus: GpuInfo[];
  admin: boolean;
  /** The PawnIO driver is installed. */
  pawnio: boolean;
}

export type SensorState = "notAdmin" | "noDriver" | "noModule" | "unsupported" | "ready" | "error";

export interface SensorStatus {
  state: SensorState;
  detail: string | null;
  source: string | null;
}

export interface ThreadLive {
  load: number | null;
  mhz: number | null;
}

export interface CpuLive {
  load: number | null;
  mhz: number | null;
  threads: ThreadLive[];
  packageTemp: number | null;
  dieTemps: { name: string; value: number }[];
  coreTemps: (number | null)[];
  coreVolts: (number | null)[];
  packageWatts: number | null;
}

export interface GpuLive {
  luid: string;
  load: number | null;
  vramUsedMb: number | null;
  coreMhz: number | null;
  memoryMhz: number | null;
  temp: number | null;
  hotspot: number | null;
  memoryTemp: number | null;
  fanRpm: number | null;
  fanPercent: number | null;
  powerW: number | null;
  volts: number | null;
}

export interface LiveReading {
  cpu: CpuLive;
  gpus: GpuLive[];
  sensors: SensorStatus;
}

// ---------------- Processes and Checkup (PC section) ----------------

export type TrustLevel = "trusted" | "check" | "suspicious" | "pending";

export interface Trust {
  level: TrustLevel;
  signer: string | null;
  reasons: string[];
}

/** Every running copy of one file, added up. */
export interface ProcessGroup {
  key: string;
  name: string;
  path: string | null;
  pids: number[];
  /** Share of the whole processor, 0 to 100. */
  cpu: number;
  /** Private working set, in bytes. */
  memory: number;
  /** Bytes per second. */
  diskRead: number;
  diskWrite: number;
  gpu: number | null;
  user: string | null;
  /** Milliseconds since 1970. */
  started: number | null;
  services: string[];
  autostart: boolean;
  critical: boolean;
  trust: Trust;
}

export interface ProcessSnapshot {
  groups: ProcessGroup[];
  cpuTotal: number;
  memoryUsed: number;
  memoryTotal: number;
  gpuAvailable: boolean;
  admin: boolean;
}

export interface StartupEntry {
  name: string;
  source: string;
  command: string;
  path: string | null;
  enabled: boolean;
  trust: Trust;
}

export type Severity = "problem" | "warning" | "fine";

export interface Finding {
  id: string;
  severity: Severity;
  title: string;
  detail: string;
  action: string;
}

/** Dates are seconds since 1970. */
export interface Inventory {
  windows: { edition: string; version: string; build: string; activated: boolean | null; uptimeSecs: number; manufacturer: string; model: string };
  cpu: { name: string; cores: number; threads: number };
  memory: { total: number; used: number; modules: { capacity: number; speed: number; configured: number }[]; slots: number | null };
  gpus: { name: string; driverVersion: string; driverDate: number | null }[];
  disks: { model: string; kind: string; size: number; health: string; wear: number | null; readErrors: number | null; powerOnHours: number | null }[];
  volumes: { letter: string; label: string; size: number; free: number; system: boolean }[];
  network: { name: string; speed: number | null; ips: string[]; dns: string[] }[];
  monitors: string[];
  audio: string[];
  antivirus: { name: string; enabled: boolean; upToDate: boolean }[] | null;
  otherFirewalls: string[];
  firewall: { name: string; on: boolean }[];
  lastUpdate: number | null;
  pendingReboot: string[];
  powerPlan: { name: string; kind: string } | null;
  pageFile: boolean | null;
  programs: number;
  startup: number;
  bugchecks: { time: number; code: string }[];
  minidumps: number;
  appCrashes: { app: string; count: number; last: number }[];
  deviceErrors: { name: string; code: number }[];
  gaps: string[];
}

export interface CheckupReport {
  inventory: Inventory;
  findings: Finding[];
  at: number;
  admin: boolean;
}

export interface CheckupProgress {
  step: number;
  total: number;
  label: string;
}

export type PerfMode = "quick" | "standard" | "full";

/** One part during one load test: clocks in MHz, temperatures in °C. */
export interface LoadRun {
  seconds: number;
  startMhz: number | null;
  endMhz: number | null;
  maxTemp: number | null;
  maxHotspot: number | null;
  maxWatts: number | null;
  avgLoad: number | null;
}

export interface PerfMachine {
  cpu: string;
  cores: number;
  threads: number;
  baseMhz: number | null;
  board: string;
  bios: string;
  windows: string;
  ramMb: number;
  ram: { slot: string; sizeMb: number; rated: number | null; configured: number | null; part: string }[];
  ramSlots: number | null;
  gpus: { name: string; integrated: boolean; vramMb: number; driver: string | null; link: string | null; maxLink: string | null; loadLink: string | null; luid: string }[];
  screens: { name: string; width: number; height: number; hz: number; maxHz: number; gpu: string }[];
  laptop: boolean;
  onBattery: boolean;
  powerPlan: string;
  powerKind: string;
  cpuMaxPercent: number | null;
  cpuMinPercent: number | null;
  vbs: boolean | null;
  hvci: boolean | null;
  gameMode: boolean;
  backgroundRecording: boolean;
  hags: boolean | null;
  idleCpu: number;
  busy: { name: string; cpu: number }[];
  wheaMonth: number | null;
}

export interface PerfScores {
  cpuSingle: number | null;
  cpuMulti: number | null;
  memoryReadGbps: number | null;
  memoryLatencyNs: number | null;
  gpuGflops: number | null;
  gpuName: string | null;
  cpuLoad: LoadRun | null;
  gpuLoad: LoadRun | null;
}

export interface Stability {
  minutes: number;
  cpuErrors: number;
  ramErrors: number;
  ramTestedMb: number;
  ramPasses: number;
  gpuErrors: number;
  wheaNew: number | null;
  cpuLoad: LoadRun | null;
  gpuLoad: LoadRun | null;
}

export interface PerfReport {
  mode: PerfMode;
  at: number;
  admin: boolean;
  version: string;
  machine: PerfMachine;
  scores: PerfScores | null;
  stability: Stability | null;
  findings: Finding[];
  gaps: string[];
}

// ---------------- Virus scan ----------------

export interface ScanSection {
  name: string;
  virtualSize: number;
  rawSize: number;
  /** 0 to 8 bits per byte; null when the section lies past what Akmē read. */
  entropy: number | null;
  executable: boolean;
  writable: boolean;
}

export interface PeInfo {
  machine: string;
  bits: number;
  /** Link time as Unix seconds. Reproducible builds put a hash here instead of a date. */
  timestamp: number;
  dll: boolean;
  driver: boolean;
  dotnet: boolean;
  subsystem: string;
  sections: ScanSection[];
  importDlls: string[];
  importFunctions: number;
  embeddedSignature: boolean;
  /** Why the file looks packed, if it does. */
  packed: string | null;
}

export interface FileSignature {
  status: "valid" | "none" | "invalid";
  signer: string | null;
  /** Signed through a Windows catalog rather than inside the file. */
  catalog: boolean;
  note: string | null;
}

export interface FileReport {
  path: string;
  name: string;
  size: number;
  kind: string;
  md5: string;
  sha1: string;
  sha256: string;
  entropy: number;
  pe: PeInfo | null;
  signature: FileSignature | null;
}

export interface DefenderResult {
  state: "clean" | "threat" | "notActive" | "missing" | "failed";
  threats: string[];
  detail: string | null;
}

export interface VtStats {
  malicious: number;
  suspicious: number;
  harmless: number;
  undetected: number;
  other: number;
}

export interface VtEngine {
  name: string;
  category: string;
  result: string | null;
}

export interface VtReport {
  sha256: string;
  name: string | null;
  typeDescription: string | null;
  stats: VtStats;
  engines: VtEngine[];
  threatLabel: string | null;
  /** Unix seconds. */
  firstSeen: number | null;
  lastAnalysis: number | null;
  reputation: number;
  timesSubmitted: number;
  link: string;
}

export interface ScanHistoryEntry {
  sha256: string;
  name: string;
  date: number;
  verdict: "clean" | "threat" | "malicious" | "suspicious" | "unknown";
  defender: DefenderResult["state"] | null;
  vt: VtStats | null;
}

// ---------------- Discord ----------------

export type DiscordPresence = "online" | "idle" | "dnd" | "invisible";

export interface DiscordProfile {
  id: string;
  username: string;
  globalName: string | null;
  avatarUrl: string | null;
  bio: string | null;
  status: DiscordPresence | null;
  customText: string | null;
  customEmoji: string | null;
}

/** Progress of a sign-in without a pasted token. */
export interface DiscordLoginEvent {
  method: "qr" | "web";
  /** qr: starting, ready, scanned, done, cancelled, expired, failed. web: done, closed, failed. */
  state: "starting" | "ready" | "scanned" | "done" | "cancelled" | "expired" | "failed" | "closed";
  /** The QR code as an SVG picture. */
  qr: string | null;
  /** Who scanned the code. */
  user: string | null;
  avatarUrl: string | null;
  profile: DiscordProfile | null;
  error: string | null;
}

export type RelationKind = "friend" | "blocked" | "incoming" | "outgoing";

export interface DiscordRelation {
  id: string;
  kind: RelationKind;
  username: string;
  globalName: string | null;
  nickname: string | null;
  avatarUrl: string | null;
}

export interface DiscordGuild {
  id: string;
  name: string;
  iconUrl: string | null;
  /** Discord does not let the owner leave. */
  owner: boolean;
  members: number | null;
}

export interface DiscordConversation {
  id: string;
  kind: "dm" | "group";
  name: string;
  avatarUrl: string | null;
  lastMessageId: string | null;
}

/** How fast a job goes. Careful is the default. */
export type DiscordPace = "careful" | "normal";

export interface RelationTask {
  id: string;
  /** remove unfriends, cancels, declines or unblocks; accept accepts a request; leave leaves a server. */
  action: "remove" | "accept" | "leave";
}

export interface DiscordJob {
  slot: "friends" | "messages";
  kind: "relations" | "scan" | "delete";
  state: "running" | "paused" | "done" | "stopped" | "failed";
  channel: string | null;
  label: string;
  total: number;
  done: number;
  failed: number;
  /** Own messages found while counting. */
  found: number;
  /** System messages that cannot be deleted. */
  skipped: number;
  /** Messages looked at while counting. */
  seen: number;
  etaSecs: number | null;
  error: string | null;
  /** Discord asked to slow down; the job now goes slower. */
  slowed: boolean;
}

// ---------------- uninstaller page ----------------

/** An installed program, from the registry ("program") or the Microsoft Store ("store"). */
export interface Program {
  id: string;
  name: string;
  publisher: string;
  version: string;
  /** "2024-01-31", when Windows knows it. */
  installDate: string | null;
  /** Bytes, as the program reports it (0 when unknown). */
  size: number;
  location: string;
  icon: string;
  source: "program" | "store";
  scope: "machine" | "user";
  hasUninstaller: boolean;
  /** It has a silent uninstall command. */
  quiet: boolean;
  needsAdmin: boolean;
}

export interface ProgramList {
  programs: Program[];
  admin: boolean;
  storeError: string | null;
}

export interface Leftover {
  id: string;
  kind: "folder" | "registry" | "shortcut";
  path: string;
  bytes: number;
  needsAdmin: boolean;
  reason: string;
}

export interface UninstallOutcome {
  name: string;
  /** The program's own uninstaller ran. */
  ran: boolean;
  exitCode: number | null;
  /** It is still in the list: the uninstall was cancelled or failed. */
  stillInstalled: boolean;
  leftovers: Leftover[];
  errors: string[];
}

export interface UninstallProgress {
  stage: "restore" | "uninstall" | "scan" | "remove";
  label: string;
}

export interface RemoveResult {
  removed: number;
  freedBytes: number;
  errors: string[];
}

// ---------------- disk space page ----------------

export interface DiskDrive {
  /** "C:\\". */
  path: string;
  label: string;
  /** "NTFS", "exFAT"... */
  fs: string;
  removable: boolean;
  total: number;
  free: number;
}

/** A file or folder of the scan. Ids belong to one scan. */
export interface DiskNode {
  id: number;
  name: string;
  size: number;
  /** Files inside, 1 for a file. */
  files: number;
  dir: boolean;
  hasChildren: boolean;
  /** Akmē was not allowed to open this folder. */
  denied: boolean;
  /** A junction or folder link, not followed. */
  link: boolean;
}

export interface DiskChildren {
  items: DiskNode[];
  /** Rows left out of the list, and their bytes. */
  more: number;
  moreBytes: number;
}

export interface DiskMapNode {
  id: number;
  name: string;
  size: number;
  dir: boolean;
  /** Without what is too small to draw: the parent's size can be larger than their sum. */
  children: DiskMapNode[];
}

export interface DiskCrumb {
  id: number;
  name: string;
}

export interface DiskMapView {
  path: string;
  trail: DiskCrumb[];
  map: DiskMapNode;
}

export interface DiskFile {
  id: number;
  name: string;
  path: string;
  size: number;
}

export interface DiskType {
  /** Lowercase, without the dot. Empty for files with no extension. */
  ext: string;
  bytes: number;
  files: number;
}

export interface DiskSummary {
  scan: number;
  path: string;
  root: DiskNode;
  folders: number;
  denied: number;
  seconds: number;
  admin: boolean;
}

export interface DiskProgress {
  files: number;
  folders: number;
  bytes: number;
  current: string;
  seconds: number;
}

export interface DiskDeleteResult {
  freed: number;
  root: DiskNode;
}

// ---------------- fans ----------------

export type FanMode = "auto" | "fixed" | "curve";
export type FanFailure = "full" | "auto";

export interface CurvePoint {
  temp: number;
  percent: number;
}

/** Settings of one fan, keyed by its id ("board0:1" or "gpu:<luid>"). */
export interface FanProfile {
  id: string;
  /** The user's name for the fan, empty for the chip's. */
  label: string;
  mode: FanMode;
  /** Duty in Fixed mode, in percent. */
  fixed: number;
  points: CurvePoint[];
  /** "cpu", "gpu:<luid>" or "board0:t2". The hottest one counts. */
  sources: string[];
  hysteresis: number;
  /** Largest duty change per second, in percent. */
  step: number;
  /** Keeps the 20% floor of a processor fan. */
  cpuFan: boolean;
  allowZero: boolean;
  forceZero: boolean;
  onFailure: FanFailure;
}

export interface FanSettings {
  applyAtStartup: boolean;
  fans: FanProfile[];
}

export interface FanInfo {
  id: string;
  name: string;
  group: string;
  rpm: number | null;
  percent: number | null;
  writable: boolean;
  controlled: boolean;
  failed: boolean;
  note: string | null;
  /** [duty, RPM] pairs from the last calibration. */
  calibration: [number, number][];
}

export interface FanSource {
  id: string;
  name: string;
  temp: number | null;
}

export type BoardState = "ready" | "notAdmin" | "noDriver" | "noModule" | "noChip" | "error";

export interface FansStatus {
  admin: boolean;
  board: BoardState;
  boardDetail: string | null;
  chips: { name: string; writable: boolean }[];
  skipped: { name: string; reason: string }[];
  fans: FanInfo[];
  sources: FanSource[];
  active: boolean;
  settings: FanSettings;
  calibrating: string | null;
}

// ---------------- file shredder ----------------

export type ShredMethod = "quick" | "standard" | "thorough";

export interface ShredTarget {
  path: string;
  name: string;
  isDir: boolean;
  bytes: number;
  files: number;
  streams: number;
}

export interface ShredPlan {
  targets: ShredTarget[];
  rejected: string[];
}

export interface ShredRequest {
  paths: string[];
  method: ShredMethod;
}

export interface ShredProgress {
  stage: "overwrite" | "done";
  label: string;
  pass: number;
  totalPasses: number;
  doneFiles: number;
  totalFiles: number;
}

export interface ShredResult {
  filesShredded: number;
  foldersRemoved: number;
  bytesWiped: number;
  streamsWiped: number;
  errors: string[];
}
