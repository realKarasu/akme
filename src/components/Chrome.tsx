import { useEffect, useRef, type KeyboardEvent } from "react";
import type { Page } from "../types";
import { useStore } from "../store";
import { api, errorText, isTauri, windowAction } from "../lib/backend";
import { vendorLabel, vibranceSummary } from "../lib/gpu";
import { AkmeLogo, Icon } from "./Icon";
import { GROUPS, SECTIONS, sectionOf, visibleTabs, type Section } from "../lib/nav";

export function TitleBar({ onHelp }: { onHelp: () => void }) {
  const { settings, info, toast, update } = useStore();
  const ready = info.update.state === "ready";
  const restart = () => api.updateInstall().catch((e) => toast(errorText(e), "bad"));
  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="brand" data-tauri-drag-region>
        <AkmeLogo size={22} />
        <span className="brand-name" data-tauri-drag-region>
          Akmē
        </span>
        <span className="chip version" data-tauri-drag-region>
          v{info.version}
        </span>
      </div>
      <div className="titlebar-right">
        <button type="button" className="title-btn" title="Questions and answers about this page" onClick={onHelp}>
          <Icon name="help" size={15} /> Questions
        </button>
        <button
          type="button"
          className={`status ${settings.tuningOn ? "on" : "off"}`}
          aria-pressed={settings.tuningOn}
          title="Turn display tuning on or off"
          onClick={() => update((s) => ({ ...s, tuningOn: !s.tuningOn }))}
        >
          <span className="dot" />
          {settings.tuningOn ? "Tuning active" : "Tuning paused"}
        </button>
        {ready && (
          <button
            type="button"
            className="chip accent update-chip"
            title={`Version ${info.update.version} is downloaded. It also installs by itself when Akmē quits.`}
            onClick={restart}
          >
            <Icon name="download" size={13} /> Restart to update
          </button>
        )}
        {!isTauri && <span className="chip warn">Browser preview</span>}
        <button type="button" className="win-btn" aria-label="Minimize" onClick={() => windowAction("minimize")}>
          <Icon name="minimize" size={16} />
        </button>
        <button type="button" className="win-btn" aria-label="Maximize" onClick={() => windowAction("maximize")}>
          <Icon name="maximize" size={13} />
        </button>
        <button type="button" className="win-btn close" aria-label="Close" onClick={() => windowAction("close")}>
          <Icon name="close" size={16} />
        </button>
      </div>
    </header>
  );
}

export function Sidebar({ page, onSection }: { page: Page; onSection: (s: Section) => void }) {
  const { info } = useStore();
  const current = sectionOf(page);
  const shown = SECTIONS.filter((s) => visibleTabs(s, info).length > 0);
  const item = (s: Section) => (
    <button
      key={s.id}
      type="button"
      className={`nav-item ${current.id === s.id ? "active" : ""}`}
      aria-current={current.id === s.id ? "page" : undefined}
      onClick={() => onSection(s)}
    >
      <Icon name={s.icon} />
      <span>{s.label}</span>
    </button>
  );

  return (
    <aside className="sidebar">
      <nav className="nav-groups" aria-label="Sections">
        {GROUPS.map((g) => {
          const items = shown.filter((s) => s.group === g.id);
          if (items.length === 0) return null;
          return (
            <div key={g.id} className="nav-group" role="group" aria-labelledby={`nav-${g.id}`}>
              <div className="nav-title" id={`nav-${g.id}`}>
                {g.label}
              </div>
              {items.map(item)}
            </div>
          );
        })}
      </nav>
      <div className="side-spacer" />
      <nav className="nav-group" aria-label="Settings">
        {shown.filter((s) => s.group === "settings").map(item)}
      </nav>
    </aside>
  );
}

export function StatusBar() {
  const { monitors } = useStore();
  const screens = monitors.length === 1 ? "1 screen" : `${monitors.length} screens`;
  const cards = [...new Set(monitors.map((m) => vendorLabel(m.vendor)))].join(" + ");
  return (
    <footer className="statusbar">
      <span>{screens}</span>
      {cards && (
        <>
          <span className="sep" />
          <span>GPU: {cards}</span>
        </>
      )}
      <span className="sep" />
      <span>{vibranceSummary(monitors)}</span>
      <span className="statusbar-right muted">Settings saved on this PC only</span>
    </footer>
  );
}

export function Toasts() {
  const { toasts } = useStore();
  return (
    <div className="toasts" role="status" aria-live="polite">
      {toasts.map((t) => (
        <div key={t.id} className={`toast ${t.tone}`}>
          {t.text}
        </div>
      ))}
    </div>
  );
}

/** The pages of the open section, as tabs above the page. Hidden when there is only one. */
/** Set when a tab is picked, so the tab keeps the focus once the new page has rendered. */
let focusTab = false;

export function SectionTabs({ page, onPage }: { page: Page; onPage: (p: Page) => void }) {
  const { info } = useStore();
  const bar = useRef<HTMLDivElement>(null);
  const tabs = visibleTabs(sectionOf(page), info);
  useEffect(() => {
    if (!focusTab) return;
    focusTab = false;
    bar.current?.querySelector<HTMLButtonElement>('[aria-selected="true"]')?.focus();
  }, [page]);
  if (tabs.length < 2) return null;
  const pick = (p: Page) => {
    if (p === page) return;
    focusTab = true;
    onPage(p);
  };
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const i = tabs.findIndex((t) => t.page === page);
    const next =
      e.key === "ArrowRight" ? (i + 1) % tabs.length
      : e.key === "ArrowLeft" ? (i - 1 + tabs.length) % tabs.length
      : e.key === "Home" ? 0
      : e.key === "End" ? tabs.length - 1
      : -1;
    if (next < 0) return;
    e.preventDefault();
    pick(tabs[next].page);
  };
  return (
    <div ref={bar} className="section-tabs" role="tablist" aria-label={sectionOf(page).label} onKeyDown={onKey}>
      {tabs.map((t) => (
        <button
          key={t.page}
          type="button"
          role="tab"
          aria-selected={t.page === page}
          tabIndex={t.page === page ? 0 : -1}
          className={`section-tab ${t.page === page ? "active" : ""}`}
          onClick={() => pick(t.page)}
        >
          {t.label}
        </button>
      ))}
    </div>
  );
}
