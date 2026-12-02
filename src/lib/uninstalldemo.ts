// Demo answers for the Uninstaller page when Akmē runs in a plain browser.
import type { Leftover, Program, ProgramList, RemoveResult, UninstallOutcome, UninstallProgress } from "../types";

const MB = 1024 * 1024;

const program = (id: string, name: string, publisher: string, version: string, installDate: string | null, size: number, more: Partial<Program> = {}): Program => ({
  id,
  name,
  publisher,
  version,
  installDate,
  size,
  location: "",
  icon: "",
  source: "program",
  scope: "machine",
  hasUninstaller: true,
  quiet: false,
  needsAdmin: false,
  ...more,
});

let programs: Program[] = [
  program("hklm64|7-Zip", "7-Zip 24.08 (x64)", "Igor Pavlov", "24.08", "2024-09-12", 5.6 * MB, { quiet: true }),
  program("hklm64|Blender", "Blender", "Blender Foundation", "4.2.3", "2024-11-02", 1180 * MB),
  program("hkcu|Discord", "Discord", "Discord Inc.", "1.0.9270", "2025-03-18", 410 * MB, { scope: "user" }),
  program("hklm32|Steam", "Steam", "Valve Corporation", "2.10.91.91", "2023-06-01", 680 * MB),
  program("hklm64|OBS", "OBS Studio", "OBS Project", "31.0.1", "2025-01-20", 520 * MB),
  program("hklm64|OldTool", "Old Tool", "Example Software", "1.2", null, 0, { hasUninstaller: false }),
  program("appx|Clipchamp.Clipchamp_3.1.0.0_neutral__yxz26nhyzhsrt", "Clipchamp", "Clipchamp", "3.1.0.0", "2024-05-04", 0, { source: "store", scope: "user", quiet: true }),
];

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

export async function demoUninstallList(): Promise<ProgramList> {
  await sleep(300);
  return { programs: [...programs], admin: true, storeError: null };
}

let found: Leftover[] = [];

export async function demoUninstallRun(id: string, force: boolean, progress: (p: UninstallProgress) => void): Promise<UninstallOutcome> {
  const p = programs.find((x) => x.id === id);
  if (!p) throw "This program is no longer in the list. Refresh the list and try again.";
  if (!force && !p.hasUninstaller) throw `${p.name} has no uninstaller of its own. Use Force remove to look for what it left.`;
  if (!force) {
    progress({ stage: "uninstall", label: `Waiting for the uninstaller of ${p.name} to close...` });
    await sleep(1200);
  }
  progress({ stage: "scan", label: `Looking for what ${p.name} left behind...` });
  await sleep(700);
  programs = programs.filter((x) => x.id !== id);
  const name = p.name.split(" ")[0];
  found = [
    { id: `folder:a-${id}`, kind: "folder", path: `C:\\Users\\Demo\\AppData\\Roaming\\${name}`, bytes: 34 * MB, needsAdmin: false, reason: "Named after the program" },
    { id: `folder:b-${id}`, kind: "folder", path: `C:\\ProgramData\\${name}`, bytes: 2 * MB, needsAdmin: false, reason: "Named after the program" },
    { id: `registry:${id}`, kind: "registry", path: `HKCU\\SOFTWARE\\${name}`, bytes: 0, needsAdmin: false, reason: "Named after the program" },
    { id: `shortcut:${id}`, kind: "shortcut", path: `C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs\\${p.name}.lnk`, bytes: 2048, needsAdmin: false, reason: "Shortcut to the program" },
  ];
  return { name: p.name, ran: !force, exitCode: force ? null : 0, stillInstalled: false, leftovers: found, errors: [] };
}

export async function demoUninstallRemove(ids: string[]): Promise<RemoveResult> {
  await sleep(400);
  const gone = found.filter((l) => ids.includes(l.id));
  found = found.filter((l) => !ids.includes(l.id));
  return { removed: gone.length, freedBytes: gone.reduce((n, l) => n + l.bytes, 0), errors: [] };
}
