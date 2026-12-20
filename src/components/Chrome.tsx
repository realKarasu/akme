import { useStore } from "../store";
import { api, errorText, isTauri, windowAction } from "../lib/backend";
import { vendorLabel, vibranceSummary } from "../lib/gpu";
import { AkmeLogo, Icon } from "./Icon";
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
