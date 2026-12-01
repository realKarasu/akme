import type { Skin } from "../types";

export interface SkinInfo {
  id: Skin;
  name: string;
  blurb: string;
  /** Accent picked when the skin is chosen. */
  accent: string;
  /** Accents that suit the skin, shown first in the swatches. */
  accents: string[];
  /** Colors for the little sample card: background, surface, text, muted. */
  sample: [string, string, string, string];
  light?: boolean;
  /** For a colour of another skin: the skin whose look it shares. */
  base?: Skin;
  /** For a colour of Akmē: the light it gives the backdrop and the logo. */
  glow?: string;
}


const AKME_SAMPLE: [string, string, string, string] = ["#0b0b0f", "#15111a", "#f5e9ea", "#9a8a8d"];

/** Akmē in other colours of light: same look, the backdrop, logo and accent change. */
const AKME_LIGHTS: { glow: string; name: string; accent: string; accents: string[]; sample: [string, string, string, string] }[] = [
  { glow: "blue", name: "Blue light", accent: "#4d8bff", accents: ["#4d8bff", "#b3cdff", "#e9eef5"], sample: ["#0b0c10", "#11151d", "#e9eef5", "#8a93a0"] },
  { glow: "green", name: "Green light", accent: "#3ddc72", accents: ["#3ddc72", "#b3f5c8", "#e9f5ee"], sample: ["#0b0d0c", "#111814", "#e9f5ee", "#8aa092"] },
  { glow: "violet", name: "Violet light", accent: "#9d5cff", accents: ["#9d5cff", "#d6bdff", "#eee9f5"], sample: ["#0c0b10", "#16121d", "#eee9f5", "#938aa0"] },
  { glow: "amber", name: "Amber light", accent: "#ffa53d", accents: ["#ffa53d", "#ffd9a8", "#f5efe9"], sample: ["#0e0c0b", "#1a1511", "#f5efe9", "#a0968a"] },
  { glow: "cyan", name: "Cyan light", accent: "#2fd8e8", accents: ["#2fd8e8", "#b0f3f8", "#e9f4f5"], sample: ["#0b0d0e", "#10181a", "#e9f4f5", "#8a9ea0"] },
  { glow: "pink", name: "Pink light", accent: "#ff5cc3", accents: ["#ff5cc3", "#ffb3e3", "#f5e9f1"], sample: ["#0e0b0d", "#1a1118", "#f5e9f1", "#a08a98"] },
  { glow: "silver", name: "White light", accent: "#e6e9f0", accents: ["#e6e9f0", "#aab3c5", "#ffffff"], sample: ["#0c0c0d", "#151517", "#f2f2f4", "#909096"] },
];

export const SKINS: SkinInfo[] = [
  {
    id: "akme",
    name: "Akmē",
    blurb: "Black, curves of light in red or seven other colours, the Akmē look",
    accent: "#ff4d5a",
    accents: ["#ff4d5a", "#ffb3b6", "#f5e9ea"],
    sample: AKME_SAMPLE,
    glow: "red",
  },
  ...AKME_LIGHTS.map((l) => ({
    id: `akme-${l.glow}` as Skin,
    name: l.name,
    blurb: `Akmē with ${l.name.toLowerCase()}`,
    accent: l.accent,
    accents: l.accents,
    sample: l.sample,
    base: "akme" as Skin,
    glow: l.glow,
  })),
  {
    id: "nebula",
    name: "Nebula",
    blurb: "Night sky, glass panels, the look from the Luna days",
    accent: "#a86dff",
    accents: [],
    sample: ["#0d0a16", "#1d1433", "#f3f1f8", "#8a8499"],
  },
  {
    id: "observatoire",
    name: "Observatoire",
    blurb: "Graphite night, quiet instruments, tick marks under the sliders",
    accent: "#b9c8e2",
    accents: ["#b9c8e2", "#e3c58f", "#9fd3c7"],
    sample: ["#0e0f11", "#15171a", "#e8e9eb", "#8a8f97"],
  },
  {
    id: "calibration",
    name: "Calibration",
    blurb: "Light measuring lab, tabs on top, grey step wedge",
    accent: "#c2410c",
    accents: ["#c2410c", "#1d4ed8", "#15803d"],
    sample: ["#f3f3f1", "#ffffff", "#16181c", "#6b7079"],
    light: true,
  },
  {
    id: "terrain",
    name: "Terrain",
    blurb: "Phosphor green, icon rail, sight brackets and keycaps",
    accent: "#9be37a",
    accents: ["#9be37a", "#e8c547", "#7ac7e3"],
    sample: ["#0f110f", "#151815", "#e4e9e1", "#8c948a"],
  },
  {
    id: "studio",
    name: "Studio",
    blurb: "Dense grading suite, histogram under the preview",
    accent: "#e5a54b",
    accents: ["#e5a54b", "#6fb3e8", "#e8e8e8"],
    sample: ["#1a1a1a", "#202020", "#ededed", "#6a6a6a"],
  },
];

export function skinInfo(id: string | undefined): SkinInfo {
  return SKINS.find((s) => s.id === id) ?? SKINS[0];
}

/** The skin whose look a skin uses: Akmē for every colour of Akmē. */
export function skinFamily(s: SkinInfo): Skin {
  return s.base ?? s.id;
}

/** Akmē and its colours, in the order they are offered. */
export const AKME_COLOURS = SKINS.filter((s) => skinFamily(s) === "akme");
