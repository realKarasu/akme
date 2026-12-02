// Fake fans for the browser demo: temperatures drift, the controller follows the curves.
import type { CurvePoint, FanInfo, FanProfile, FanSettings, FansStatus, FanSource } from "../types";

const FANS: { id: string; name: string; group: string; max: number }[] = [
  { id: "board0:0", name: "Processor fan", group: "Nuvoton NCT6798D", max: 1900 },
  { id: "board0:1", name: "System fan 1", group: "Nuvoton NCT6798D", max: 1400 },
  { id: "board0:2", name: "System fan 2", group: "Nuvoton NCT6798D", max: 1400 },
  { id: "gpu:demo", name: "Graphics card fan", group: "Demo graphics card", max: 3200 },
];

let settings: FanSettings = { applyAtStartup: false, fans: [] };
let active = false;
const duty: Record<string, number> = {};
const calibration: Record<string, [number, number][]> = {};
let calibrating: { id: string; steps: number[]; at: number; ticks: number } | null = null;
let t = 0;

/** A fan with no saved settings: left to the firmware, processor floor on motherboard headers. */
export function defaultProfile(id: string): FanProfile {
  return {
    id,
    label: "",
    mode: "auto",
    fixed: 50,
    points: [
      { temp: 30, percent: 25 },
      { temp: 50, percent: 40 },
      { temp: 70, percent: 70 },
      { temp: 85, percent: 100 },
    ],
    sources: ["cpu"],
    hysteresis: 3,
    step: 5,
    cpuFan: id.startsWith("board"),
    allowZero: false,
    forceZero: false,
    onFailure: "full",
  };
}

/** The same math as the Rust side, kept small for the demo. */
export function curveAt(points: CurvePoint[], temp: number): number {
  const p = [...points].sort((a, b) => a.temp - b.temp);
  if (p.length === 0) return 100;
  if (temp <= p[0].temp) return p[0].percent;
  if (temp >= p[p.length - 1].temp) return p[p.length - 1].percent;
  for (let i = 1; i < p.length; i++) {
    const a = p[i - 1];
    const b = p[i];
    if (temp <= b.temp) return b.temp === a.temp ? b.percent : a.percent + ((b.percent - a.percent) * (temp - a.temp)) / (b.temp - a.temp);
  }
  return p[p.length - 1].percent;
}

export function floorOf(p: FanProfile): number {
  if (p.cpuFan) return p.forceZero ? 0 : 20;
  return p.allowZero ? 0 : 10;
}

function sources(): FanSource[] {
  return [
    { id: "cpu", name: "Processor", temp: 48 + 14 * Math.sin(t / 9) + 3 * Math.sin(t / 2.3) },
    { id: "gpu:demo", name: "Demo graphics card", temp: 55 + 12 * Math.sin(t / 13 + 1) },
    { id: "board0:t0", name: "Motherboard System", temp: 36 + 3 * Math.sin(t / 20) },
  ];
}

function profile(id: string): FanProfile {
  return settings.fans.find((p) => p.id === id) ?? defaultProfile(id);
}

function auto(id: string, temps: FanSource[]): number {
  const cpu = temps[0].temp ?? 50;
  const gpu = temps[1].temp ?? 50;
  if (id.startsWith("gpu")) return gpu < 50 ? 0 : 30 + (gpu - 50);
  return 30 + Math.max(0, cpu - 40) * 0.8;
}

export function demoFansStatus(): FansStatus {
  t += 1;
  const temps = sources();
  if (calibrating) {
    const c = calibrating;
    duty[c.id] = c.steps[c.at];
    c.ticks += 1;
    if (c.ticks >= 4) {
      const f = FANS.find((x) => x.id === c.id)!;
      (calibration[c.id] ??= []).push([c.steps[c.at], Math.round((f.max * c.steps[c.at]) / 100)]);
      c.at += 1;
      c.ticks = 0;
      if (c.at >= c.steps.length) calibrating = null;
    }
  }
  const fans: FanInfo[] = FANS.map((f) => {
    const p = profile(f.id);
    let controlled = active && p.mode !== "auto";
    let target = auto(f.id, temps);
    if (calibrating?.id === f.id) {
      controlled = true;
      target = duty[f.id];
    } else if (controlled) {
      const hot = Math.max(...p.sources.map((s) => temps.find((x) => x.id === s)?.temp ?? 100));
      const want = p.mode === "fixed" ? p.fixed : curveAt(p.points, hot);
      const prev = duty[f.id] ?? want;
      const stepped = p.step > 0 ? Math.max(prev - p.step, Math.min(prev + p.step, want)) : want;
      target = Math.min(100, Math.max(floorOf(p), stepped));
    }
    duty[f.id] = target;
    return {
      id: f.id,
      name: f.name,
      group: f.group,
      rpm: target <= 0 ? 0 : Math.round((f.max * target) / 100 + 15 * Math.sin(t + f.max)),
      percent: Math.round(target),
      writable: true,
      controlled,
      failed: false,
      note: null,
      calibration: calibration[f.id] ?? [],
    };
  });
  return {
    admin: true,
    board: "ready",
    boardDetail: null,
    chips: [{ name: "Nuvoton NCT6798D", writable: true }],
    skipped: [],
    fans,
    sources: temps,
    active,
    settings,
    calibrating: calibrating?.id ?? null,
  };
}

export function demoFansApply(s: FanSettings): FansStatus {
  settings = s;
  active = true;
  return demoFansStatus();
}

export function demoFansRestore(): void {
  active = false;
}

export function demoFansCalibrate(id: string): void {
  if (calibrating) throw new Error("A calibration is already running.");
  const floor = floorOf(profile(id));
  calibrating = { id, steps: [100, 80, 60, 40, 30, 20].filter((d) => d >= floor), at: 0, ticks: 0 };
}
