import aimMask from "../assets/sections/aim.png";
import discordMask from "../assets/sections/discord.png";
import displayMask from "../assets/sections/display.png";
import gamesMask from "../assets/sections/games.png";
import lookMask from "../assets/sections/look.png";
import pcMask from "../assets/sections/pc.png";
import settingsMask from "../assets/sections/settings.png";
import systemMask from "../assets/sections/system.png";

// The section icons, solid shapes cut like the Akmē A. Each one is an alpha mask
// painted with the text colour, so hover and active states still recolour it.
const MASKS: Record<string, string> = {
  "section-display": displayMask,
  "section-aim": aimMask,
  "section-games": gamesMask,
  "section-system": systemMask,
  "section-look": lookMask,
  "section-settings": settingsMask,
  "section-pc": pcMask,
  "section-discord": discordMask,
};

// Simple line icons drawn for Akmē (24 x 24 grid, stroke based).
const PATHS: Record<string, string> = {
  pulse: "M2 12h5l3-9 4 18 3-9h5",
  drive: "M3 13l3-9h12l3 9v7H3z M3 13h18 M16 16.5h2 M6 16.5h.1",
  star: "M12 2l3 6.5 7 1-5 5 1.2 7-6.2-3.4-6.2 3.4 1.2-7-5-5 7-1z",
  sidebar: "M3 4h18v16H3z M9 4v16",
  people: "M9 4a3 3 0 1 0 .01 0 M2 20v-2a7 5 0 0 1 14 0v2 M16 4a3 3 0 0 1 0 6 M18 14q4 1 4 6",
  servers: "M3 4h18v6H3z M3 14h18v6H3z M6 7h1 M6 17h1",
  message: "M3 4h18v13H9l-6 4z M7 9h10 M7 12h6",
  display: "M3 5h18v11H3z M8 20h8 M12 16v4",
  presets: "M4 4h7v7H4z M13 4h7v7h-7z M4 13h7v7H4z M13 13h7v7h-7z",
  crosshair: "M12 3v5 M12 16v5 M3 12h5 M16 12h5 M12 12h.01 M12 7a5 5 0 1 0 .01 0",
  optimizer: "M13 2 4 14h7l-1 8 9-12h-7z",
  binds: "M3 7h18v10H3z M7 11h.01 M11 11h.01 M15 11h.01 M8 14h8",
  theme: "M12 3a9 9 0 1 0 9 9c0-1-1-1.5-2-1.5h-2.5a2 2 0 0 1-1.6-3.2l.4-.6c.7-1-.1-2.7-1.3-2.7z M7.5 11h.01 M10 7.5h.01 M15 7.5h.01",
  settings:
    "M12 9a3 3 0 1 0 .01 0 M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1-2 3.4-.2-.1a1.6 1.6 0 0 0-1.9.1 7 7 0 0 1-1.6.9 1.6 1.6 0 0 0-1 1.5V23H9v-.3a1.6 1.6 0 0 0-1-1.5 7 7 0 0 1-1.6-.9 1.6 1.6 0 0 0-1.9-.1l-.2.1-2-3.4.1-.1a1.6 1.6 0 0 0 .3-1.8 7 7 0 0 1 0-2 1.6 1.6 0 0 0-.3-1.8l-.1-.1 2-3.4.2.1a1.6 1.6 0 0 0 1.9-.1A7 7 0 0 1 8 7.8a1.6 1.6 0 0 0 1-1.5V6h4v.3a1.6 1.6 0 0 0 1 1.5 7 7 0 0 1 1.6.9 1.6 1.6 0 0 0 1.9.1l.2-.1 2 3.4-.1.1a1.6 1.6 0 0 0-.3 1.8 7 7 0 0 1 0 2z",
  chevron: "M6 9l6 6 6-6",
  minimize: "M6 12h12",
  maximize: "M6 6h12v12H6z",
  close: "M6 6l12 12 M18 6 6 18",
  reset: "M4 12a8 8 0 1 0 2.3-5.6 M4 4v4h4",
  plus: "M12 5v14 M5 12h14",
  trash: "M4 7h16 M9 7V4h6v3 M6 7l1 13h10l1-13",
  shred: "M6 3h9l3 3v5H6z M4 11h16v4H4z M7 15v6 M10.5 15v5 M13.5 15v6 M17 15v5",
  target: "M12 5a7 7 0 1 0 .01 0 M12 9a3 3 0 1 0 .01 0 M12 2v3 M12 19v3 M2 12h3 M19 12h3",
  edit: "M4 20h4L19 9l-4-4L4 16z",
  share: "M8 12h8 M12 8l4 4-4 4 M4 4v16",
  copy: "M8 8h11v11H8z M5 16V5h11",
  check: "M5 12l5 5 9-10",
  download: "M12 4v11 M7 10l5 5 5-5 M5 20h14",
  image: "M3 5h18v14H3z M3 16l5-5 4 4 3-3 6 6 M15.5 9h.01",
  folder: "M3 6h6l2 2h10v11H3z",
  sparkle: "M12 3l1.8 5.4L19 10l-5.2 1.6L12 17l-1.8-5.4L5 10l5.2-1.6z M19 16l.7 2 2 .7-2 .7-.7 2-.7-2-2-.7 2-.7z",
  broom: "M14 3l-4 9 M6 13h8l2 8H4z M8 17v4 M12 17v4",
  mouse: "M8 4h8v16H8z M12 4v6",
  borderless: "M4 9V4h5 M15 4h5v5 M20 15v5h-5 M9 20H4v-5 M9 9h6v6H9z",
  games: "M7 8h10a5 5 0 0 1 5 5v1.5a2.5 2.5 0 0 1-4.6 1.4L16 14H8l-1.4 1.9A2.5 2.5 0 0 1 2 14.5V13a5 5 0 0 1 5-5z M7.5 10.5v3 M6 12h3 M15.5 11h.01 M17.5 13h.01",
  zoom: "M10 4a6 6 0 1 0 .01 0 M15 15l5 5 M10 7v6 M7 10h6",
  eye: "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z M12 9a3 3 0 1 0 .01 0",
  power: "M12 3v8 M6.3 7a8 8 0 1 0 11.4 0",
  info: "M12 3a9 9 0 1 0 .01 0 M12 11v6 M12 7.5h.01",
  debloat: "M12 3l8 4.5v9L12 21l-8-4.5v-9z M4 7.5l8 4.5 8-4.5 M12 12v9",
  cursor: "M5 3l5.5 16 2.3-6.7L19.5 10z",
  help: "M12 3a9 9 0 1 0 .01 0 M9.6 9.6a2.5 2.5 0 1 1 3.6 2.2c-.8.4-1.2 1-1.2 1.9 M12 17h.01",
  search: "M11 4a7 7 0 1 0 .01 0 M16 16l4 4",
  wheel: "M12 3a9 9 0 1 0 .01 0 M12 3v18 M3 12h18 M5.6 5.6l12.8 12.8 M18.4 5.6 5.6 18.4",
  "part-cpu": "M7 7h10v10H7z M10 10h4v4h-4z M9 3v4 M12 3v4 M15 3v4 M9 17v4 M12 17v4 M15 17v4 M3 9h4 M3 12h4 M3 15h4 M17 9h4 M17 12h4 M17 15h4",
  "part-board": "M3 3h18v18H3z M6 6h6v6H6z M15 6h3v8h-3z M6 15h9 M6 18h9 M18 17h.01",
  "part-gpu": "M2 7h20v10H2z M8 9a3 3 0 1 0 .01 0 M16 9a3 3 0 1 0 .01 0 M5 17v3h9v-3",
  "part-ram": "M2 7h20v8H2z M5 10h3v2H5z M10.5 10h3v2h-3z M16 10h3v2h-3z M4 15v2 M8 15v2 M12 15v2 M16 15v2 M20 15v2",
};

export function Icon({ name, size = 18, className }: { name: string; size?: number; className?: string }) {
  const mask = MASKS[name];
  if (mask) {
    const m = `url(${mask}) center / contain no-repeat`;
    return (
      <svg className={className} width={size} height={size} viewBox="0 0 24 24" aria-hidden="true" style={{ mask: m, WebkitMask: m }}>
        <rect width="24" height="24" fill="currentColor" />
      </svg>
    );
  }
  const d = PATHS[name] ?? PATHS.info;
  return (
    <svg
      className={className}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={d} />
    </svg>
  );
}

/** The Akmē mark: a slanted A with a cut instead of a crossbar, red or the colour of the Akmē light. */
export function AkmeLogo({ size = 26 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="163 138 705 705" aria-hidden="true">
      <defs>
        <linearGradient id="akme-stroke" x1="0" y1="1" x2="1" y2="0">
          <stop offset="0" style={{ stopColor: "var(--logo-1, #ff4352)" }} />
          <stop offset="0.5" style={{ stopColor: "var(--logo-2, #e3283a)" }} />
          <stop offset="1" style={{ stopColor: "var(--logo-3, #ff6470)" }} />
        </linearGradient>
        <linearGradient id="akme-leg" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" style={{ stopColor: "var(--logo-4, #6e0710)" }} />
          <stop offset="1" style={{ stopColor: "var(--logo-5, #a01424)" }} />
        </linearGradient>
      </defs>
      <path d="M540 535H708L848 768H662Z" fill="url(#akme-leg)" />
      <path d="M183 768H380L802 212H606Z" fill="url(#akme-stroke)" />
    </svg>
  );
}
