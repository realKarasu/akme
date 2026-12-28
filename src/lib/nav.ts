import type { AppState, Page } from "../types";

type Platform = Pick<AppState, "platform" | "optimizer">;
type Availability = "all" | "windows" | "desktop" | "optimizer";

export interface Entry {
  page: Page;
  label: string;
  icon: string;
  availability: Availability;
}

function entry(page: Page, label: string, icon: string, availability: Availability = "windows"): Entry {
  return { page, label, icon, availability };
}

export interface Menu {
  id: string;
  label: string;
  icon: string;
  items: Entry[];
}

export const GROUPS: { label: string; items: (Entry | Menu)[] }[] = [
  {
    label: "Gaming",
    items: [
      entry("crosshair", "Crosshair", "section-aim", "all"),
      entry("zoom", "Zoom", "zoom"),
      entry("autoclicker", "Auto Clicker", "mouse"),
      {
        id: "display", label: "Display", icon: "section-display",
        items: [
          entry("display", "Color & Gamma", "display", "all"),
          entry("presets", "Presets", "presets", "all"),
          entry("calibration", "Calibration", "wheel", "all"),
        ],
      },
      {
        id: "games", label: "Games", icon: "section-games",
        items: [entry("games", "Game Optimization", "games"), entry("borderless", "Borderless", "borderless")],
      },
    ],
  },
  {
    label: "PC & Performance",
    items: [
      {
        id: "diagnostics", label: "Diagnostics", icon: "pulse",
        items: [
          entry("checkup", "Health Check", "check"),
          entry("perf", "Performance Test", "pulse"),
          entry("scan", "Virus Scan", "search"),
        ],
      },
      {
        id: "hardware", label: "Hardware", icon: "section-pc",
        items: [
          entry("hardware", "Components", "part-cpu"),
          entry("fans", "Fans & Cooling", "wheel"),
          entry("processes", "Processes", "part-board"),
        ],
      },
      {
        id: "optimization", label: "Optimization", icon: "section-system",
        items: [entry("optimizer", "Optimizer", "optimizer", "optimizer"), entry("debloat", "Debloat", "debloat")],
      },
      {
        id: "storage", label: "Storage", icon: "drive",
        items: [
          entry("disk", "Disk Analyzer", "drive", "desktop"),
          entry("clean", "Deep Clean", "broom", "desktop"),
          entry("uninstall", "Uninstaller", "trash"),
          entry("shredder", "File Shredder", "shred"),
        ],
      },
    ],
  },
  {
    label: "Personal",
    items: [
      {
        id: "discord", label: "Discord", icon: "section-discord",
        items: [
          entry("discord", "Account", "section-discord"),
          entry("friends", "Friends", "people"),
          entry("servers", "Servers", "servers"),
          entry("messages", "Messages", "message"),
        ],
      },
      {
        id: "appearance", label: "Appearance", icon: "section-look",
        items: [entry("theme", "Themes", "theme", "all"), entry("cursor", "Cursors", "cursor")],
      },
    ],
  },
];

export const FOOTER = [
  entry("binds", "Shortcuts", "binds", "all"),
  entry("settings", "Settings", "section-settings", "all"),
];

const items = GROUPS.flatMap((group) => group.items);
export const menus = items.filter((item): item is Menu => "items" in item);
export const entries = [...items.flatMap((item) => "items" in item ? item.items : [item]), ...FOOTER];
export const parentMenu = (page: Page) => menus.find((menu) => menu.items.some((item) => item.page === page));
export const pageLabel = (page: Page) => entries.find((item) => item.page === page)?.label ?? "Akme";

export function pageShown(page: Page, info: Platform): boolean {
  switch (entries.find((item) => item.page === page)?.availability) {
    case "all": return true;
    case "optimizer": return info.optimizer;
    case "desktop": return info.platform === "windows" || info.platform === "macos";
    case "windows": return info.platform === "windows";
    default: return false;
  }
}
