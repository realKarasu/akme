import { useEffect, useRef, useState } from "react";
import type { Page, Theme } from "./types";
import { StoreProvider, useStore } from "./store";
import { api, isTauri } from "./lib/backend";
import { SkyCanvas } from "./components/SkyCanvas";
import { AkmeBackdrop } from "./components/AkmeBackdrop";
import { SectionTabs, Sidebar, StatusBar, TitleBar, Toasts } from "./components/Chrome";
import { pageLabel, pageShown, sectionOf, visibleTabs, type Section } from "./lib/nav";
import { HelpList } from "./components/Help";
import { Icon } from "./components/Icon";
import { helpFor } from "./lib/help";
import { DebloatPage } from "./pages/DebloatPage";
import { CursorPage } from "./pages/CursorPage";
import { HardwarePage } from "./pages/HardwarePage";
import { FansPage } from "./pages/FansPage";
import { ProcessesPage } from "./pages/ProcessesPage";
import { CheckupPage } from "./pages/CheckupPage";
import { PerfPage } from "./pages/PerfPage";
import { UninstallPage } from "./pages/UninstallPage";
import { ScanPage } from "./pages/ScanPage";
import { DiskPage } from "./pages/DiskPage";
import { DiscordPage } from "./pages/DiscordPage";
import { FriendsPage } from "./pages/FriendsPage";
import { MessagesPage } from "./pages/MessagesPage";
import { DisplayPage } from "./pages/Display";
import { PresetsPage } from "./pages/Presets";
import { CrosshairPage } from "./pages/CrosshairPage";
import { ZoomPage } from "./pages/ZoomPage";
import { BorderlessPage } from "./pages/BorderlessPage";
import { GamesPage } from "./pages/GamesPage";
import { OptimizerPage } from "./pages/Optimizer";
import { CleanPage } from "./pages/CleanPage";
import { BindsPage } from "./pages/Binds";
import { ThemePage } from "./pages/ThemePage";
import { SettingsPage } from "./pages/SettingsPage";
import { skinFamily, skinInfo } from "./lib/skins";

const FONTS: Record<Theme["font"], string> = {
  hanken: '"Hanken Grotesk", "Segoe UI", system-ui, sans-serif',
  segoe: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif',
  bahnschrift: 'Bahnschrift, "Segoe UI", system-ui, sans-serif',
  mono: '"JetBrains Mono", Consolas, monospace',
};
const RADII: Record<Theme["radius"], [string, string]> = {
  sharp: ["6px", "4px"],
  soft: ["18px", "10px"],
  round: ["26px", "16px"],
};

function mix(hex: string, with_: number[], amount: number): string {
  const n = parseInt(hex.replace("#", ""), 16);
  if (!Number.isFinite(n)) return hex;
  const c = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v, i) =>
    Math.round(v + (with_[i] - v) * amount),
  );
  return `#${c.map((v) => v.toString(16).padStart(2, "0")).join("")}`;
}

function applyTheme(t: Theme) {
  const root = document.documentElement;
  const r = root.style;
  const skin = skinInfo(t.skin);
  const accent = /^#[0-9a-f]{6}$/i.test(t.accent) ? t.accent : skin.accent;
  root.dataset.skin = skinFamily(skin);
  if (skin.glow) root.dataset.glow = skin.glow;
  else delete root.dataset.glow;
  r.setProperty("--accent", accent);
  // On the light skin the second accent is a darker shade, so it still reads as ink.
  r.setProperty(
    "--accent-2",
    skin.light
      ? mix(accent, [0, 0, 0], 0.2)
      : mix(accent, [255, 255, 255], 0.45),
  );
  r.setProperty("--accent-tint", `${accent}1c`);
  r.setProperty("--accent-soft", `${accent}33`);
  // Font, corners and glass belong to Nebula; the other skins set their own in skins.css.
  const own = ["--blur", "--glow", "--glass", "--font", "--r-panel", "--r-ctl"];
  if (skin.id !== "nebula") {
    own.forEach((k) => r.removeProperty(k));
    return;
  }
  const e = Math.min(100, Math.max(0, t.effect)) / 100;
  r.setProperty("--blur", `${Math.round(4 + e * 22)}px`);
  r.setProperty("--glow", `${(e * 0.6).toFixed(2)}`);
  r.setProperty(
    "--glass",
    `rgba(255,255,255,${(0.035 + e * 0.04).toFixed(3)})`,
  );
  r.setProperty("--font", FONTS[t.font] ?? FONTS.hanken);
  r.setProperty("--r-panel", RADII[t.radius]?.[0] ?? "18px");
  r.setProperty("--r-ctl", RADII[t.radius]?.[1] ?? "10px");
}

/** The questions of the page in front, in a sheet that slides over the right side. */
function HelpSheet({ page, open, onClose }: { page: Page; open: boolean; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }, [open]);
  const { info } = useStore();
  const own = helpFor(page, info.platform);
  const general = helpFor("");
  return (
    <dialog
      ref={ref}
      className="help-sheet"
      aria-label="Questions"
      onClose={onClose}
      onClick={(e) => {
        // A click on the dimmed part, outside the sheet, closes it.
        if (e.target === ref.current) onClose();
      }}
    >
      {open && (
        <div className="help-sheet-body">
          <div className="help-sheet-head">
            <div>
              <h2>Questions</h2>
              <p className="muted small">{own === general ? "How Akmē works." : `About the ${pageLabel(page)} page.`}</p>
            </div>
            <button type="button" className="icon-btn" aria-label="Close" onClick={onClose}>
              <Icon name="close" size={16} />
            </button>
          </div>
          <HelpList items={own} />
          {own !== general && (
            <>
              <h3 className="help-sheet-more">About Akmē</h3>
              <HelpList items={general} />
            </>
          )}
        </div>
      )}
    </dialog>
  );
}

function Shell() {
  const { settings, info, scanTarget } = useStore();
  const [page, setPageState] = useState<Page>("display");
  // The tab last opened in each section, so going back to a section lands on it again.
  const lastTab = useRef<Record<string, Page>>({});
  const setPage = (p: Page) => {
    lastTab.current[sectionOf(p).id] = p;
    setPageState(p);
  };
  const openSection = (s: Section) => {
    const last = lastTab.current[s.id];
    const tabs = visibleTabs(s, info);
    setPage(last && tabs.some((t) => t.page === last) ? last : tabs[0].page);
  };
  const [background, setBackground] = useState<string | null>(null);
  const [help, setHelp] = useState(false);

  // After a restart as administrator, Akmē opens on the page that asked for it.
  useEffect(() => {
    const start = info.startPage as Page | null;
    if (start && pageShown(start, info)) setPage(start);
  }, [info.startPage]);

  // "Scan this file" on another page opens the Virus scan page with that file.
  useEffect(() => {
    if (scanTarget && pageShown("scan", info)) setPage("scan");
  }, [scanTarget]);

  useEffect(() => applyTheme(settings.theme), [settings.theme]);
  useEffect(() => {
    api
      .getBackground()
      .then(setBackground)
      .catch(() => setBackground(null));
  }, []);
  useEffect(() => {
    document.documentElement.classList.toggle("in-app", isTauri);
  }, []);

  const custom = settings.theme.background === "custom" && background;
  const skinId = skinFamily(skinInfo(settings.theme.skin));
  const backdrop = skinId === "nebula" || skinId === "akme";

  return (
    <div className="app">
      {backdrop && (
        <div className="backdrop">
          {custom ? (
            <div
              className="custom-bg"
              style={{ backgroundImage: `url(${background})` }}
            />
          ) : skinId === "akme" ? (
            <AkmeBackdrop />
          ) : (
            <SkyCanvas />
          )}
          <div className="backdrop-shade" />
        </div>
      )}
      <TitleBar onHelp={() => setHelp(true)} />
      <div className="body">
        <Sidebar page={page} onSection={openSection} />
        <main className="content" key={page}>
          {info.note && <p className="note warn platform-note">{info.note}</p>}
          <SectionTabs page={page} onPage={setPage} />
          {page === "display" && <DisplayPage />}
          {page === "presets" && <PresetsPage />}
          {page === "crosshair" && <CrosshairPage />}
          {page === "zoom" && info.platform === "windows" && <ZoomPage />}
          {page === "borderless" && info.platform === "windows" && <BorderlessPage />}
          {page === "games" && info.platform === "windows" && <GamesPage />}
          {page === "optimizer" && info.optimizer && <OptimizerPage />}
          {page === "clean" && (info.platform === "windows" || info.platform === "macos") && <CleanPage />}
          {page === "debloat" && info.platform === "windows" && <DebloatPage />}
          {page === "hardware" && info.platform === "windows" && <HardwarePage />}
          {page === "fans" && info.platform === "windows" && <FansPage />}
          {page === "processes" && info.platform === "windows" && <ProcessesPage />}
          {page === "checkup" && info.platform === "windows" && <CheckupPage />}
          {page === "perf" && info.platform === "windows" && <PerfPage />}
          {page === "scan" && info.platform === "windows" && <ScanPage />}
          {page === "uninstall" && info.platform === "windows" && <UninstallPage />}
          {page === "disk" && (info.platform === "windows" || info.platform === "macos") && <DiskPage />}
          {page === "discord" && info.platform === "windows" && <DiscordPage />}
          {page === "friends" && info.platform === "windows" && <FriendsPage />}
          {page === "messages" && info.platform === "windows" && <MessagesPage />}
          {page === "cursor" && info.platform === "windows" && <CursorPage />}
          {page === "binds" && <BindsPage />}
          {page === "theme" && (
            <ThemePage background={background} onBackground={setBackground} />
          )}
          {page === "settings" && <SettingsPage />}
        </main>
      </div>
      <StatusBar />
      <HelpSheet page={page} open={help} onClose={() => setHelp(false)} />
      <Toasts />
    </div>
  );
}

export default function App() {
  return (
    <StoreProvider>
      <Shell />
    </StoreProvider>
  );
}
