// Product photos and the configuration card of the hardware page. Pure helpers, tested by npm test.
import type { GpuInfo, HardwareReport, PhotoAsk } from "../types";
import { megabytes } from "./hardware.ts";

/** Card makers by PCI subsystem vendor, the lower half of the subsystem id (SUBSYS_DDDDVVVV). */
const CARD_MAKERS: Record<number, string> = {
  0x1043: "ASUS",
  0x1458: "Gigabyte",
  0x1462: "MSI",
  0x1da2: "Sapphire",
  0x174b: "Sapphire",
  0x148c: "PowerColor",
  0x1682: "XFX",
  0x19da: "Zotac",
  0x196e: "PNY",
  0x1569: "Palit",
  0x10b0: "Gainward",
  0x1b4c: "KFA2",
  0x1849: "ASRock",
  0x3842: "EVGA",
  0x1acc: "Inno3D",
  0x7377: "Colorful",
};

/** The brand of the card itself, when the chip maker sold it to another company. */
export function cardMaker(g: Pick<GpuInfo, "subsysId" | "vendorId">): string | null {
  const vendor = g.subsysId & 0xffff;
  if (!vendor || vendor === g.vendorId) return null;
  return CARD_MAKERS[vendor] ?? null;
}

const SHORT: [RegExp, string][] = [
  [/asustek|\basus\b/i, "ASUS"],
  [/micro-star|\bmsi\b/i, "MSI"],
  [/gigabyte/i, "Gigabyte"],
  [/asrock/i, "ASRock"],
  [/biostar/i, "Biostar"],
  [/hewlett|\bhp\b/i, "HP"],
  [/dell/i, "Dell"],
  [/lenovo/i, "Lenovo"],
];

/** "Gigabyte Technology Co., Ltd." becomes "Gigabyte". */
export function shortMaker(maker: string | null | undefined): string | null {
  const m = (maker ?? "").trim();
  if (!m || /^(to be filled|default string|system manufacturer|o\.?e\.?m)/i.test(m)) return null;
  for (const [re, name] of SHORT) if (re.test(m)) return name;
  const cut = m
    .replace(/[,.]/g, " ")
    .replace(/\b(co|ltd|inc|corp|corporation|technology|technologies|computer|international|limited|gmbh)\b/gi, " ")
    .replace(/\s+/g, " ")
    .trim();
  return cut || m;
}

/** "Gigabyte B550 GAMING X V2", or null when the firmware gives no model. */
export function boardTitle(r: HardwareReport): string | null {
  const model = r.board.model?.trim();
  if (!model) return null;
  const maker = shortMaker(r.board.maker);
  return maker && !model.toLowerCase().includes(maker.toLowerCase()) ? `${maker} ${model}` : model;
}

/** The memory speed the modules run at now. */
export function memorySpeed(r: HardwareReport): number | null {
  const m = r.memory.modules.find((x) => x.configuredMts || x.speedMts);
  return m ? (m.configuredMts ?? m.speedMts) : null;
}

/** "32 GB, 3,600 MT/s". */
export function memoryLine(r: HardwareReport): string | null {
  const speed = memorySpeed(r);
  const total = megabytes(r.memory.totalMb);
  return [total, speed ? `${speed.toLocaleString("en-US")} MT/s` : null].filter(Boolean).join(", ") || null;
}

export function gpuTitle(g: GpuInfo): string {
  const maker = cardMaker(g);
  return maker ? `${maker} ${g.name}` : g.name;
}

/** The lines of the configuration card, without empty ones. */
export function configLines(r: HardwareReport): [label: string, value: string][] {
  // Processor graphics are not a card worth listing next to one.
  const cards = r.gpus.filter((g) => !g.integrated);
  const gpus = (cards.length ? cards : r.gpus).map(gpuTitle);
  const lines: [string, string | null][] = [
    ["CPU", r.cpu.name.trim() || null],
    [gpus.length > 1 ? "GPUs" : "GPU", gpus.join(", ") || null],
    ["RAM", memoryLine(r)],
  ];
  return lines.filter((l): l is [string, string] => !!l[1]);
}

/** The configuration as plain text, for its Copy button. */
export function configText(r: HardwareReport): string {
  const out = [`Motherboard: ${boardTitle(r) ?? "Unknown"}`, ...configLines(r).map(([k, v]) => `${k}: ${v}`)];
  return out.join("\n") + "\n";
}

/** What each photo is looked up by. Only names: never a serial, a user or a machine name. */
export function photoAsks(r: HardwareReport): { board: PhotoAsk | null; cpu: PhotoAsk | null; gpus: (PhotoAsk | null)[]; ram: PhotoAsk | null } {
  const model = r.board.model?.trim();
  const board: PhotoAsk | null = model ? { kind: "board", maker: shortMaker(r.board.maker), model } : null;
  const cpu: PhotoAsk | null = r.cpu.name.trim() ? { kind: "cpu", maker: null, model: r.cpu.name.trim() } : null;
  const gpus = r.gpus.map((g): PhotoAsk | null => (g.name.trim() ? { kind: "gpu", maker: cardMaker(g), model: g.name.trim() } : null));
  const mod = r.memory.modules.find((m) => m.partNumber?.trim());
  const ram: PhotoAsk | null = mod ? { kind: "ram", maker: mod.maker?.trim() || null, model: mod.partNumber!.trim() } : null;
  return { board, cpu, gpus, ram };
}
