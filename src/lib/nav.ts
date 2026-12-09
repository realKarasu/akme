import type { AppState, Page } from "../types";

export interface Tab {
  page: Page;
  label: string;
  /** The name the Questions sheet uses for the page. */
  name: string;
  windowsOnly?: boolean;
  /** A Windows page that also exists on macOS. */
  mac?: boolean;
}

export interface Section {
  id: string;
  label: string;
  icon: string;
  group: GroupId;
  tabs: Tab[];
}

export type GroupId = "optimization" | "gaming" | "settings";

/** The labelled groups of the sidebar, in order. Settings sits apart at the bottom. */
export const GROUPS: { id: Exclude<GroupId, "settings">; label: string }[] = [
  { id: "optimization", label: "Optimization" },
  { id: "gaming", label: "Gaming" },
];

/** The menu: sections in two groups plus Settings, each with its pages as tabs. */
export const SECTIONS: Section[] = [
  {
    id: "display",
    label: "Display",
    icon: "section-display",
    group: "gaming",
    tabs: [
      { page: "display", label: "Adjust", name: "Display" },
      { page: "presets", label: "Presets", name: "Presets" },
    ],
  },
  {
    id: "aim",
    label: "Aim",
    icon: "section-aim",
    group: "gaming",
    tabs: [
      { page: "crosshair", label: "Crosshair", name: "Crosshair" },
      { page: "zoom", label: "Zoom", name: "Zoom", windowsOnly: true },
    ],
  },
  {
    id: "games",
    label: "Games",
    icon: "section-games",
    group: "gaming",
    tabs: [
      { page: "games", label: "Performance", name: "Games", windowsOnly: true },
      { page: "borderless", label: "Borderless", name: "Borderless", windowsOnly: true },
    ],
  },
  {
    id: "system",
    label: "System",
    icon: "section-system",
    group: "optimization",
    tabs: [
      { page: "optimizer", label: "Optimizer", name: "Optimizer" },
      { page: "clean", label: "Clean", name: "Clean", windowsOnly: true, mac: true },
      { page: "debloat", label: "Debloat", name: "Debloat", windowsOnly: true },
      { page: "uninstall", label: "Uninstall", name: "Uninstaller", windowsOnly: true },
      { page: "disk", label: "Disk space", name: "Disk space", windowsOnly: true, mac: true },
    ],
  },
  {
    id: "pc",
    label: "PC",
    icon: "section-pc",
    group: "optimization",
    tabs: [
      { page: "hardware", label: "Hardware", name: "Hardware", windowsOnly: true },
      { page: "fans", label: "Fans", name: "Fans", windowsOnly: true },
      { page: "processes", label: "Processes", name: "Processes", windowsOnly: true },
      { page: "checkup", label: "Checkup", name: "Checkup", windowsOnly: true },
      { page: "perf", label: "Performance", name: "Performance test", windowsOnly: true },
      { page: "scan", label: "Virus scan", name: "Virus scan", windowsOnly: true },
    ],
  },
  {
    id: "discord",
    label: "Discord",
    icon: "section-discord",
    group: "gaming",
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
    group: "gaming",
    tabs: [
      { page: "theme", label: "Theme", name: "Theme" },
      { page: "cursor", label: "Cursor", name: "Cursor", windowsOnly: true },
    ],
  },
  {
    id: "settings",
    label: "Settings",
    icon: "section-settings",
    group: "settings",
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
  return !!tab && (!tab.windowsOnly || info.platform === "windows" || (!!tab.mac && info.platform === "macos"));
}

export function visibleTabs(section: Section, info: Pick<AppState, "platform" | "optimizer">): Tab[] {
  return section.tabs.filter((t) => pageShown(t.page, info));
}

export function sectionOf(page: Page): Section {
  return SECTIONS.find((s) => s.tabs.some((t) => t.page === page)) ?? SECTIONS[0];
}

/** The name of a page, as the Questions sheet shows it. */
export const pageLabel = (page: Page) => SECTIONS.flatMap((s) => s.tabs).find((t) => t.page === page)?.name ?? "Akmē";
