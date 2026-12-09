// The hardware page: number formatting, the plain text report and the browser demo.
import type { CacheInfo, CpuInfo, GpuInfo, GpuLive, HardwareReport, LiveReading, MemoryModule, SensorStatus } from "../types";

/** A label and its value. Rows without a value are left out. */
export type Fact = [label: string, value: string | null | undefined];

const n0 = (v: number) => Math.round(v).toLocaleString("en-US");

export const mhz = (v: number | null | undefined) => (v == null ? null : `${n0(v)} MHz`);
export const pct = (v: number | null | undefined) => (v == null ? null : `${Math.round(v)}%`);
export const celsius = (v: number | null | undefined) => (v == null ? null : `${v.toFixed(1)} °C`);
export const volts = (v: number | null | undefined) => (v == null ? null : `${v.toFixed(3)} V`);
export const watts = (v: number | null | undefined) => (v == null ? null : `${v.toFixed(v >= 100 ? 0 : 1)} W`);
export const rpm = (v: number | null | undefined) => (v == null ? null : `${n0(v)} RPM`);

/** Megabytes as Windows shows them: 32768 is "32 GB", 24560 is "24 GB", 512 is "512 MB". */
export function megabytes(mb: number | null | undefined): string | null {
  if (mb == null) return null;
  if (mb < 1024) return `${n0(mb)} MB`;
  const gb = mb / 1024;
  return `${gb >= 10 ? Math.round(gb) : Number(gb.toFixed(1))} GB`;
}

export function kilobytes(kb: number): string {
  if (kb < 1024) return `${kb} KB`;
  const mb = kb / 1024;
  return `${Number.isInteger(mb) ? mb : mb.toFixed(1)} MB`;
}

/** "8 x 48 KB, 12-way" or "96 MB, 16-way". */
export function cacheText(c: CacheInfo): string {
  const size = c.count > 1 ? `${c.count} x ${kilobytes(c.sizeKb)}` : kilobytes(c.sizeKb);
  return c.ways > 0 ? `${size}, ${c.ways}-way` : size;
}

export function cacheLabel(c: CacheInfo): string {
  return c.kind === "Unified" ? `L${c.level}` : `L${c.level} ${c.kind.toLowerCase()}`;
}

export const hex = (v: number, digits = 4) => v.toString(16).toUpperCase().padStart(digits, "0");

export function cpuFacts(cpu: CpuInfo): Fact[] {
  return [
    ["Name", cpu.name],
    ["Vendor", cpu.vendor],
    ["Codename", cpu.codename],
    ["Family, model, stepping", `${hex(cpu.family, 1)}h, ${hex(cpu.model, 1)}h, ${cpu.stepping}`],
    ["Socket", cpu.socket],
    ["Cores", `${cpu.cores} cores, ${cpu.threads} threads${cpu.packages > 1 ? `, ${cpu.packages} processors` : ""}`],
    ["Core types", cpu.coreSplit],
    ["Base clock", mhz(cpu.baseMhz)],
    ["Max clock", mhz(cpu.maxMhz)],
    ["Bus clock", mhz(cpu.busMhz)],
  ];
}

export function boardFacts(r: HardwareReport): Fact[] {
  const b = r.board;
  const system = [b.systemMaker, b.systemModel].filter(Boolean).join(" ");
  return [
    ["Maker", b.maker],
    ["Model", b.model],
    ["Revision", b.revision],
    ["System", system && system !== [b.maker, b.model].filter(Boolean).join(" ") ? system : null],
    ["BIOS vendor", b.biosVendor],
    ["BIOS version", b.biosVersion],
    ["BIOS date", b.biosDate],
  ];
}

export function moduleSpeed(m: MemoryModule): string | null {
  if (m.configuredMts && m.speedMts && m.configuredMts !== m.speedMts) return `${n0(m.configuredMts)} MT/s (rated ${n0(m.speedMts)})`;
  const v = m.configuredMts ?? m.speedMts;
  return v ? `${n0(v)} MT/s` : null;
}

export function moduleTitle(m: MemoryModule, i: number): string {
  return m.slot ?? m.bank ?? `Module ${i + 1}`;
}

export function gpuFacts(g: GpuInfo): Fact[] {
  const link = g.link && g.maxLink && g.maxLink !== g.link ? `${g.link} (card supports ${g.maxLink})` : (g.link ?? g.maxLink);
  return [
    ["Vendor", g.vendor],
    ["Device", `${hex(g.vendorId)}:${hex(g.deviceId)} rev ${hex(g.revision, 2)}`],
    ["Subsystem", g.subsysId ? hex(g.subsysId, 8) : null],
    ["Video memory", g.vramMb > 0 ? megabytes(g.vramMb) : null],
    ["Shared memory", g.sharedMb > 0 ? megabytes(g.sharedMb) : null],
    ["Driver version", g.driverVersion],
    ["Driver date", g.driverDate],
    ["Driver provider", g.driverProvider],
    ["Bus", link],
    ["Location", g.location],
  ];
}

export function gpuLiveFacts(g: GpuInfo, l: GpuLive | undefined): Fact[] {
  if (!l) return [];
  const used = l.vramUsedMb == null ? null : g.vramMb > 0 ? `${megabytes(l.vramUsedMb)} of ${megabytes(g.vramMb)}` : megabytes(l.vramUsedMb);
  const fan = [rpm(l.fanRpm), pct(l.fanPercent)].filter(Boolean).join(", ") || null;
  return [
    ["Load", pct(l.load)],
    ["Core clock", mhz(l.coreMhz)],
    ["Memory clock", mhz(l.memoryMhz)],
    ["Video memory used", used],
    ["Temperature", celsius(l.temp)],
    ["Hotspot", celsius(l.hotspot)],
    ["Memory temperature", celsius(l.memoryTemp)],
    ["Fan", fan],
    ["Power", watts(l.powerW)],
    ["Core voltage", volts(l.volts)],
  ];
}

export function cpuLiveFacts(live: LiveReading | null): Fact[] {
  const c = live?.cpu;
  if (!c) return [];
  return [
    ["Load", pct(c.load)],
    ["Clock", mhz(c.mhz)],
    ["Temperature", celsius(c.packageTemp)],
    ...c.dieTemps.map((d): Fact => [d.name, celsius(d.value)]),
    ["Package power", watts(c.packageWatts)],
  ];
}

/** What the sensor state means, in one line. */
export function sensorText(s: SensorStatus): string {
  switch (s.state) {
    case "ready":
      return `Processor sensors read through ${s.source ?? "PawnIO"}.`;
    case "notAdmin":
      return "PawnIO is installed. Akmē needs administrator to read processor temperatures and voltages.";
    case "noDriver":
      return "Processor temperatures and voltages need the PawnIO driver, which comes with Akmē, and administrator.";
    case "noModule":
      return "This copy of Akmē has no PawnIO modules, so processor sensors are off.";
    case "unsupported":
      return "No PawnIO module reads this processor yet.";
    case "error":
      return s.detail ?? "The processor sensors could not be read.";
  }
}

const rows = (facts: Fact[], indent = "  ") => {
  const kept = facts.filter((f): f is [string, string] => !!f[1]);
  const width = Math.max(0, ...kept.map(([k]) => k.length));
  return kept.map(([k, v]) => `${indent}${`${k}:`.padEnd(width + 2)}${v}`);
};

/** The whole page as plain text, for "Copy as text". */
export function reportText(r: HardwareReport, live: LiveReading | null): string {
  const out: string[] = ["Akmē hardware report", ""];
  out.push("Processor", ...rows([...cpuFacts(r.cpu), ...r.cpu.caches.map((c): Fact => [cacheLabel(c), cacheText(c)]), ...cpuLiveFacts(live)]));
  if (r.cpu.instructions.length) out.push(`  Instructions: ${r.cpu.instructions.join(", ")}`);
  const cores = live?.cpu.coreTemps ?? [];
  const coreVolts = live?.cpu.coreVolts ?? [];
  const perCore = Array.from({ length: Math.max(cores.length, coreVolts.length) }, (_, i): Fact => [
    `Core ${i}`,
    [celsius(cores[i]), volts(coreVolts[i])].filter(Boolean).join(", ") || null,
  ]);
  out.push(...rows(perCore));
  if (live) out.push(`  Sensors: ${sensorText(live.sensors)}`);

  out.push("", "Motherboard and BIOS", ...rows(boardFacts(r)));

  const m = r.memory;
  out.push("", "Memory", ...rows([["Total", megabytes(m.totalMb)], ["Slots", m.slots ? `${m.modules.length} of ${m.slots} used` : null]]));
  m.modules.forEach((mod, i) => {
    const line = [megabytes(mod.sizeMb), mod.kind, moduleSpeed(mod), mod.maker, mod.partNumber].filter(Boolean).join(", ");
    out.push(`  ${moduleTitle(mod, i)}: ${line}`);
  });

  for (const g of r.gpus) {
    const l = live?.gpus.find((x) => x.luid === g.luid);
    out.push("", `Graphics: ${g.name}`, ...rows([...gpuFacts(g), ...gpuLiveFacts(g, l)]));
  }
  return out.join("\n") + "\n";
}

// ---------------- browser demo ----------------

export const DEMO_REPORT: HardwareReport = {
  cpu: {
    name: "AMD Ryzen 7 7800X3D 8-Core Processor",
    vendor: "AMD",
    family: 0x19,
    model: 0x61,
    stepping: 2,
    codename: "Raphael (Zen 4)",
    packages: 1,
    cores: 8,
    threads: 16,
    coreSplit: null,
    baseMhz: 4200,
    maxMhz: 5050,
    busMhz: 100,
    socket: "AM5",
    caches: [
      { level: 1, kind: "Data", sizeKb: 32, count: 8, ways: 8, lineSize: 64 },
      { level: 1, kind: "Instruction", sizeKb: 32, count: 8, ways: 8, lineSize: 64 },
      { level: 2, kind: "Unified", sizeKb: 1024, count: 8, ways: 8, lineSize: 64 },
      { level: 3, kind: "Unified", sizeKb: 98304, count: 1, ways: 16, lineSize: 64 },
    ],
    instructions: ["MMX", "SSE", "SSE2", "SSE3", "SSSE3", "SSE4.1", "SSE4.2", "AVX", "AVX2", "AVX-512", "FMA3", "AES", "SHA", "x86-64", "AMD-V"],
  },
  board: {
    maker: "Example Boards",
    model: "X670 Demo WIFI",
    revision: "1.0",
    systemMaker: null,
    systemModel: null,
    biosVendor: "American Megatrends International, LLC.",
    biosVersion: "F10",
    biosDate: "2026-06-12",
  },
  memory: {
    totalMb: 32768,
    slots: 4,
    modules: [
      { slot: "DIMM 1", bank: null, sizeMb: 16384, kind: "DDR5", speedMts: 6000, configuredMts: 6000, maker: "Demo Memory", partNumber: "DM5-6000C30-16" },
      { slot: "DIMM 2", bank: null, sizeMb: 16384, kind: "DDR5", speedMts: 6000, configuredMts: 6000, maker: "Demo Memory", partNumber: "DM5-6000C30-16" },
    ],
  },
  gpus: [
    {
      index: 0,
      name: "AMD Radeon RX 7800 XT",
      vendor: "AMD",
      vendorId: 0x1002,
      deviceId: 0x747e,
      subsysId: 0x0e341002,
      revision: 0xc8,
      vramMb: 16368,
      sharedMb: 16384,
      driverVersion: "32.0.21001.9024",
      driverDate: "2026-09-30",
      driverProvider: "Advanced Micro Devices, Inc.",
      location: "PCI bus 3, device 0, function 0",
      pciBus: 3,
      link: "PCIe 4.0 x16",
      maxLink: "PCIe 4.0 x16",
      integrated: false,
      luid: "luid_0x00000000_0x0000d1a2",
    },
  ],
  admin: false,
  pawnio: false,
};

let demoTick = 0;
const wave = (base: number, spread: number, phase = 0) => base + spread * Math.sin(demoTick / 3 + phase);

export function demoLive(): LiveReading {
  demoTick++;
  const threads = Array.from({ length: 16 }, (_, i) => ({ load: Math.max(0, wave(22, 18, i)), mhz: wave(4600, 350, i * 0.7) }));
  return {
    cpu: {
      load: threads.reduce((a, t) => a + (t.load ?? 0), 0) / threads.length,
      mhz: Math.max(...threads.map((t) => t.mhz ?? 0)),
      threads,
      packageTemp: null,
      dieTemps: [],
      coreTemps: [],
      coreVolts: [],
      packageWatts: null,
    },
    gpus: [
      {
        luid: DEMO_REPORT.gpus[0].luid,
        load: Math.max(0, wave(38, 30)),
        vramUsedMb: Math.round(wave(5200, 400)),
        coreMhz: wave(2100, 300),
        memoryMhz: 2425,
        temp: wave(56, 4),
        hotspot: wave(71, 6),
        memoryTemp: wave(62, 2),
        fanRpm: wave(1100, 120),
        fanPercent: wave(31, 3),
        powerW: wave(140, 60),
        volts: wave(0.95, 0.08),
      },
    ],
    sensors: { state: "noDriver", detail: null, source: null },
  };
}
