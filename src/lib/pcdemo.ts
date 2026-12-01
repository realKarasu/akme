// Demo answers for the Processes and Checkup pages when Akmē runs in a plain browser.
import type { CheckupProgress, CheckupReport, ProcessGroup, ProcessSnapshot, StartupEntry, Trust } from "../types";

const MB = 1024 * 1024;
const GB = 1024 * MB;
const now = () => Date.now();

const trusted = (signer: string): Trust => ({ level: "trusted", signer, reasons: [`Signed by ${signer}.`] });
const check = (...reasons: string[]): Trust => ({ level: "check", signer: null, reasons });

type Seed = [name: string, path: string | null, cpu: number, memory: number, trust: Trust, more?: Partial<ProcessGroup>];

const SEEDS: Seed[] = [
  ["chrome.exe", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", 4.2, 1380 * MB, trusted("Google LLC"), { pids: [4120, 4188, 5012, 6630, 7104, 7720], gpu: 3 }],
  ["Discord.exe", "C:\\Users\\Demo\\AppData\\Local\\Discord\\app-1.0.9270\\Discord.exe", 1.1, 520 * MB, trusted("Discord Inc."), { pids: [8840, 8912, 9020], autostart: true }],
  ["steam.exe", "C:\\Program Files (x86)\\Steam\\steam.exe", 0.4, 180 * MB, trusted("Valve Corp."), { autostart: true }],
  ["explorer.exe", "C:\\Windows\\explorer.exe", 0.6, 140 * MB, trusted("Microsoft Windows")],
  ["svchost.exe", "C:\\Windows\\System32\\svchost.exe", 0.9, 410 * MB, trusted("Microsoft Windows"), { pids: [1020, 1100, 1240, 1388, 1460, 1532, 1610], user: "SYSTEM", services: ["Dhcp", "EventLog", "Schedule", "Winmgmt"] }],
  ["MsMpEng.exe", "C:\\ProgramData\\Microsoft\\Windows Defender\\Platform\\4.18.24090.11-0\\MsMpEng.exe", 0.3, 220 * MB, trusted("Microsoft Windows"), { user: "SYSTEM", services: ["WinDefend"] }],
  ["csrss.exe", "C:\\Windows\\System32\\csrss.exe", 0.1, 2 * MB, trusted("Microsoft Windows"), { critical: true, user: "SYSTEM", pids: [612, 704] }],
  ["dwm.exe", "C:\\Windows\\System32\\dwm.exe", 1.8, 95 * MB, trusted("Microsoft Windows"), { gpu: 12, user: "DWM-1" }],
  ["updater.exe", "C:\\Users\\Demo\\AppData\\Roaming\\Helper\\updater.exe", 0.2, 14 * MB, { level: "suspicious", signer: null, reasons: ["Not signed: nothing proves who made it.", "It starts with Windows from a user folder without a signature.", "It starts with Windows."] }, { autostart: true }],
  ["tool.exe", "D:\\Tools\\tool.exe", 0, 8 * MB, check("Not signed: nothing proves who made it.", "It lives outside the usual program folders.")],
  ["System", null, 0.4, 0, check("Part of Windows, no file to check."), { critical: true, user: "SYSTEM", pids: [4] }],
];

let tick = 0;

export function demoProcesses(): ProcessSnapshot {
  tick++;
  const wave = (i: number) => Math.abs(Math.sin(tick / 3 + i));
  const groups = SEEDS.map(([name, path, cpu, memory, trust, more], i): ProcessGroup => ({
    key: (path ?? name).toLowerCase(),
    name,
    path,
    pids: [1000 + i * 37],
    cpu: Math.round(cpu * (0.6 + wave(i)) * 10) / 10,
    memory,
    diskRead: i % 3 === 0 ? Math.round(wave(i) * 2 * MB) : 0,
    diskWrite: i % 4 === 0 ? Math.round(wave(i + 1) * 600 * 1024) : 0,
    gpu: null,
    user: "Demo",
    started: now() - (i + 1) * 47 * 60 * 1000,
    services: [],
    autostart: false,
    critical: false,
    // The first look shows the signature check still running, as the app does.
    trust: tick === 1 && path ? { level: "pending", signer: null, reasons: ["Checking the signature."] } : trust,
    ...more,
  }));
  const cpuTotal = groups.reduce((a, g) => a + g.cpu, 0);
  return { groups, cpuTotal, memoryUsed: 13.4 * GB, memoryTotal: 32 * GB, gpuAvailable: true, admin: false };
}

export function demoStartup(): StartupEntry[] {
  return [
    { name: "Discord", source: "Registry, this user", command: "\"C:\\Users\\Demo\\AppData\\Local\\Discord\\Update.exe\" --processStart Discord.exe", path: "C:\\Users\\Demo\\AppData\\Local\\Discord\\Update.exe", enabled: true, trust: trusted("Discord Inc.") },
    { name: "Steam", source: "Registry, this user", command: "\"C:\\Program Files (x86)\\Steam\\steam.exe\" -silent", path: "C:\\Program Files (x86)\\Steam\\steam.exe", enabled: true, trust: trusted("Valve Corp.") },
    { name: "SecurityHealth", source: "Registry, all users", command: "%windir%\\system32\\SecurityHealthSystray.exe", path: "C:\\Windows\\System32\\SecurityHealthSystray.exe", enabled: true, trust: trusted("Microsoft Windows") },
    { name: "Helper", source: "Registry, this user", command: "C:\\Users\\Demo\\AppData\\Roaming\\Helper\\updater.exe /silent", path: "C:\\Users\\Demo\\AppData\\Roaming\\Helper\\updater.exe", enabled: true, trust: { level: "suspicious", signer: null, reasons: ["Not signed: nothing proves who made it.", "It starts with Windows from a user folder without a signature."] } },
    { name: "Spotify", source: "Registry, this user", command: "\"C:\\Users\\Demo\\AppData\\Roaming\\Spotify\\Spotify.exe\" --autostart", path: "C:\\Users\\Demo\\AppData\\Roaming\\Spotify\\Spotify.exe", enabled: false, trust: trusted("Spotify AB") },
  ];
}

const DAY = 24 * 3600;

export async function demoCheckup(progress: (p: CheckupProgress) => void): Promise<CheckupReport> {
  const steps = ["Windows and the PC", "Graphics", "Disks", "Network and sound", "Protection", "Updates and settings", "Crashes", "Devices"];
  for (let i = 0; i < steps.length; i++) {
    progress({ step: i + 1, total: steps.length, label: steps[i] });
    await new Promise((r) => setTimeout(r, 220));
  }
  const at = Math.floor(now() / 1000);
  return {
    at,
    admin: false,
    inventory: {
      windows: { edition: "Windows 11 Pro", version: "24H2", build: "26100.2605", activated: true, uptimeSecs: 9 * DAY + 3600 * 5, manufacturer: "Demo", model: "Desktop PC" },
      cpu: { name: "AMD Ryzen 7 7800X3D 8-Core Processor", cores: 8, threads: 16 },
      memory: { total: 32 * GB, used: 13.4 * GB, modules: [16 * GB, 16 * GB].map((capacity) => ({ capacity, speed: 6000, configured: 4800 })), slots: 4 },
      gpus: [{ name: "AMD Radeon RX 7800 XT", driverVersion: "32.0.12011.1036", driverDate: at - 40 * DAY }],
      disks: [
        { model: "Samsung SSD 990 PRO 2TB", kind: "NVMe", size: 2000 * GB, health: "Healthy", wear: null, readErrors: null, powerOnHours: null },
        { model: "WDC WD20EZAZ", kind: "HDD", size: 2000 * GB, health: "Healthy", wear: null, readErrors: null, powerOnHours: null },
      ],
      volumes: [
        { letter: "C:", label: "", size: 930 * GB, free: 41 * GB, system: true },
        { letter: "D:", label: "Games", size: 1860 * GB, free: 620 * GB, system: false },
      ],
      network: [{ name: "Ethernet (Realtek Gaming 2.5GbE)", speed: 1_000_000_000, ips: ["192.168.1.20"], dns: ["192.168.1.1"] }],
      monitors: ["DELL AW2725DF"],
      audio: ["Realtek USB Audio", "AMD High Definition Audio Device"],
      antivirus: [{ name: "Microsoft Defender Antivirus", enabled: true, upToDate: true }],
      otherFirewalls: [],
      firewall: ["Domain", "Private", "Public"].map((name) => ({ name, on: true })),
      lastUpdate: at - 52 * DAY,
      pendingReboot: [],
      powerPlan: { name: "Balanced", kind: "balanced" },
      pageFile: true,
      programs: 84,
      startup: 4,
      bugchecks: [],
      minidumps: 0,
      appCrashes: [{ app: "game.exe", count: 3, last: at - 2 * DAY }],
      deviceErrors: [],
      gaps: ["Disk wear and errors: Windows only shares them with an administrator."],
    },
    findings: [
      { id: "systemDrive", severity: "problem", title: "C: is almost full", detail: "41 GB free of 930 GB (4%). Windows needs room for updates and the page file.", action: "Open the Clean page, or move games and downloads to another drive." },
      { id: "updates", severity: "warning", title: "No update for 52 days", detail: "The newest update was installed 52 days ago.", action: "Open Settings > Windows Update and check for updates." },
      { id: "ramSpeed", severity: "warning", title: "Memory runs below its rated speed", detail: "The sticks are rated 6000 MT/s and run at 4800 MT/s.", action: "Turn on EXPO or XMP in the BIOS, if the PC is stable with it." },
      { id: "appCrashes", severity: "warning", title: "game.exe crashed 3 times", detail: "In the last 30 days, last time 2 days ago.", action: "Update the program and your graphics driver. If it goes on, check its forum." },
      { id: "antivirus", severity: "fine", title: "Antivirus on and up to date", detail: "Microsoft Defender Antivirus.", action: "" },
      { id: "firewall", severity: "fine", title: "Firewall on", detail: "On for every network type.", action: "" },
      { id: "bugchecks", severity: "fine", title: "No blue screen in 30 days", detail: "Windows logged no crash of the whole system.", action: "" },
    ],
  };
}
