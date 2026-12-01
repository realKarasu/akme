import type { AppState, Page } from "../types";

export interface Tab {
  page: Page;
  label: string;
  /** The name the Questions sheet uses for the page. */
  name: string;
  windowsOnly?: boolean;
}

export interface Section {
  id: string;
  label: string;
  icon: string;
  tabs: Tab[];
}

/** The menu: eight sections, each with its pages as tabs. */
export const SECTIONS: Section[] = [
  {
    id: "display",
    label: "Display",
    icon: "section-display",
    tabs: [
      { page: "display", label: "Adjust", name: "Display" },
      { page: "presets", label: "Presets", name: "Presets" },
    ],
  },
  {
    id: "aim",
    label: "Aim",
    icon: "section-aim",
    tabs: [
      { page: "crosshair", label: "Crosshair", name: "Crosshair" },
      { page: "zoom", label: "Zoom", name: "Zoom", windowsOnly: true },
    ],
  },
  {
    id: "games",
    label: "Games",
    icon: "section-games",
    tabs: [
      { page: "games", label: "Performance", name: "Games", windowsOnly: true },
      { page: "borderless", label: "Borderless", name: "Borderless", windowsOnly: true },
    ],
  },
  {
    id: "system",
    label: "System",
    icon: "section-system",
    tabs: [
      { page: "optimizer", label: "Optimizer", name: "Optimizer" },
      { page: "clean", label: "Clean", name: "Clean", windowsOnly: true },
      { page: "debloat", label: "Debloat", name: "Debloat", windowsOnly: true },
    ],
  },
  {
    id: "pc",
    label: "PC",
    icon: "section-pc",
    tabs: [
      { page: "hardware", label: "Hardware", name: "Hardware", windowsOnly: true },
      { page: "processes", label: "Processes", name: "Processes", windowsOnly: true },
      { page: "checkup", label: "Checkup", name: "Checkup", windowsOnly: true },
      { page: "scan", label: "Virus scan", name: "Virus scan", windowsOnly: true },
    ],
  },
  {
    id: "discord",
    label: "Discord",
    icon: "section-discord",
    tabs: [
      { page: "discord", label: "Account", name: "Discord", windowsOnly: true },
      { page: "friends", label: "Friends", name: "Friends", windowsOnly: true },
      { page: "messages", label: "Messages", name: "Messages", windowsOnly: true },
    ],
  },
  {
    id: "look",
    label: "Look",
    icon: "section-look",
    tabs: [
      { page: "theme", label: "Theme", name: "Theme" },
      { page: "cursor", label: "Cursor", name: "Cursor", windowsOnly: true },
    ],
  },
  {
    id: "settings",
    label: "Settings",
    icon: "section-settings",
    tabs: [
      { page: "settings", label: "General", name: "Settings" },
      { page: "binds", label: "Binds", name: "Binds" },
    ],
  },
];

/** Whether a page exists on this system. */
export function pageShown(page: Page, info: Pick<AppState, "platform" | "optimizer">): boolean {
  if (page === "optimizer") return info.optimizer;
  const tab = SECTIONS.flatMap((s) => s.tabs).find((t) => t.page === page);
  return !!tab && (!tab.windowsOnly || info.platform === "windows");
}

export function visibleTabs(section: Section, info: Pick<AppState, "platform" | "optimizer">): Tab[] {
  return section.tabs.filter((t) => pageShown(t.page, info));
}

export function sectionOf(page: Page): Section {
  return SECTIONS.find((s) => s.tabs.some((t) => t.page === page)) ?? SECTIONS[0];
}

/** The name of a page, as the Questions sheet shows it. */
export const pageLabel = (page: Page) => SECTIONS.flatMap((s) => s.tabs).find((t) => t.page === page)?.name ?? "Akmē";
