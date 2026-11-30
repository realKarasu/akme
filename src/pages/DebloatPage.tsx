import { useCallback, useEffect, useMemo, useState } from "react";
import type { DebloatCategory, DebloatItem, DebloatReport } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { count } from "../lib/format";
import { Icon } from "../components/Icon";
import { Chip, Panel, Segmented, Toggle } from "../components/ui";

const GROUPS: { id: DebloatCategory; title: string; subtitle: string }[] = [
  { id: "privacy", title: "Privacy", subtitle: "What Windows records and sends to Microsoft." },
  { id: "ads", title: "Ads and suggestions", subtitle: "Tips, promoted apps and offers inside Windows." },
  { id: "ai", title: "Copilot and AI", subtitle: "Copilot, Recall and the AI buttons in Windows apps." },
  { id: "taskbar", title: "Taskbar and Start", subtitle: "Buttons and feeds you may not use." },
  { id: "explorer", title: "File Explorer", subtitle: "How folders and menus look." },
  { id: "system", title: "System", subtitle: "Background features of Windows." },
  { id: "services", title: "Services", subtitle: "Programs Windows keeps running in the background." },
  { id: "apps", title: "Preinstalled apps", subtitle: "Removed for your account. They come back from the Microsoft Store." },
];

type Preset = "minimal" | "recommended" | "advanced" | "custom";
const LEVEL: Record<Preset, number> = { custom: 0, minimal: 1, recommended: 2, advanced: 3 };
const LEVEL_NAME = ["", "Minimal", "Recommended", "Advanced", "By hand"];
const PRESET_NOTE: Record<Preset, string> = {
  minimal: "Tracking, ads and suggested apps. Nothing you would notice day to day.",
  recommended: "Minimal, plus Copilot, Recall and the taskbar extras most people never use.",
  advanced: "Recommended, plus services and features some people rely on. Read the list before you apply.",
  custom: "Starts from how your PC is now. Tick what you want.",
};

/** Luna can change this item now. */
const free = (i: DebloatItem) => i.available && !i.needsAdmin;
/** The ticks a preset gives: what is already in place, plus everything up to its level. */
const ticksFor = (items: DebloatItem[], preset: Preset) =>
  new Set(items.filter((i) => i.on || (free(i) && i.level <= LEVEL[preset])).map((i) => i.id));

export function DebloatPage() {
  const { toast } = useStore();
  const [report, setReport] = useState<DebloatReport | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [preset, setPreset] = useState<Preset>("custom");
  const [query, setQuery] = useState("");
  const [restorePoint, setRestorePoint] = useState(true);
  const [busy, setBusy] = useState<"load" | "apply" | "undo" | "admin" | "explorer" | null>("load");
  const [after, setAfter] = useState<string[]>([]);
  const [errors, setErrors] = useState<string[]>([]);

  const show = useCallback((r: DebloatReport) => {
    setReport(r);
    setPicked(new Set(r.items.filter((i) => i.on).map((i) => i.id)));
    setPreset("custom");
  }, []);

  useEffect(() => {
    api
      .debloatStatus()
      .then(show)
      .catch((e) => toast(errorText(e), "bad"))
      .finally(() => setBusy(null));
  }, [show, toast]);

  const items = useMemo(() => report?.items ?? [], [report]);
  const turnOn = items.filter((i) => picked.has(i.id) && !i.on && free(i));
  const turnOff = items.filter((i) => !picked.has(i.id) && i.on && i.reversible && !i.needsAdmin);
  const removing = turnOn.filter((i) => i.category === "apps");
  const changes = turnOn.length + turnOff.length;
  const inPlace = items.filter((i) => i.on && i.category !== "apps").length;
  const locked = items.filter((i) => i.needsAdmin && i.available).length;

  const choose = (p: Preset) => {
    setPreset(p);
    setPicked(ticksFor(items, p));
  };

  const tick = (id: string, on: boolean) => {
    setPreset("custom");
    setPicked((old) => {
      const next = new Set(old);
      if (on) next.add(id);
      else next.delete(id);
      return next;
    });
  };

  const apply = async () => {
    setBusy("apply");
    const kinds = [...new Set([...turnOn, ...turnOff].map((i) => i.after).filter(Boolean))];
    try {
      const r = await api.debloatApply(turnOn.map((i) => i.id), turnOff.map((i) => i.id), restorePoint && !!report?.admin);
      show(r.report);
      setErrors(r.errors);
      setAfter(kinds);
      const done = changes - r.errors.length;
      if (r.errors.length === 0) toast(`${count(done, "change")} applied.`, "good");
      else toast(`${count(Math.max(done, 0), "change")} applied, ${r.errors.length} did not go through.`, "info");
    } catch (e) {
      toast(errorText(e), "bad");
    }
    setBusy(null);
  };

  const undo = async () => {
    setBusy("undo");
    try {
      const r = await api.debloatUndoAll();
      show(r.report);
      setErrors(r.errors);
      setAfter(["explorer"]);
      toast(r.errors.length ? `Put back, except ${count(r.errors.length, "setting")}.` : "Everything Luna changed is back as it was.", r.errors.length ? "info" : "good");
    } catch (e) {
      toast(errorText(e), "bad");
    }
    setBusy(null);
  };

  const restartAdmin = async () => {
    setBusy("admin");
    try {
      await api.restartAdmin("debloat");
    } catch (e) {
      toast(errorText(e), "bad");
      setBusy(null);
    }
  };

  const restartExplorer = async () => {
    setBusy("explorer");
    try {
      await api.restartExplorer();
      setAfter((a) => a.filter((k) => k !== "explorer"));
    } catch (e) {
      toast(errorText(e), "bad");
    }
    setBusy(null);
  };

  const q = query.trim().toLowerCase();
  const shown = q ? items.filter((i) => `${i.title} ${i.desc}`.toLowerCase().includes(q)) : items;
  // Two columns of about the same length.
  const columns: (typeof GROUPS)[] = [[], []];
  const length = [0, 0];
  for (const g of GROUPS) {
    const n = shown.filter((i) => i.category === g.id).length;
    if (n === 0) continue;
    const c = length[0] <= length[1] ? 0 : 1;
    columns[c].push(g);
    length[c] += n + 2;
  }

  return (
    <div className="page debloat-page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Debloat</h1>
            {report && <Chip tone={inPlace > 0 ? "good" : "plain"}>{inPlace > 0 ? `${count(inPlace, "switch", "switches")} in place` : "Nothing changed yet"}</Chip>}
          </div>
          <p className="muted">
            Turn off the tracking, ads, Copilot extras and preinstalled apps of Windows. Every switch can be put back, except removed apps, which come back from the Microsoft Store.
          </p>
          <div className="debloat-preset">
            <Segmented
              value={preset}
              options={[
                { value: "minimal", label: "Minimal" },
                { value: "recommended", label: "Recommended" },
                { value: "advanced", label: "Advanced" },
                { value: "custom", label: "Custom" },
              ]}
              onChange={(v) => choose(v as Preset)}
            />
            <span className="muted small">{PRESET_NOTE[preset]}</span>
          </div>
        </div>
        <div className="hero-actions">
          <button type="button" className="btn primary" disabled={!!busy || changes === 0} onClick={apply}>
            <Icon name="check" size={15} /> {busy === "apply" ? "Applying..." : changes ? `Apply ${count(changes, "change")}` : "Apply"}
          </button>
          <button type="button" className="btn ghost" disabled={!!busy || !report || report.changed === 0} onClick={undo}>
            <Icon name="reset" size={15} /> {busy === "undo" ? "Putting back..." : "Undo everything"}
          </button>
          {report?.admin && (
            <label className="debloat-check">
              <input type="checkbox" checked={restorePoint} onChange={(e) => setRestorePoint(e.target.checked)} />
              <span className="muted small">Make a restore point first</span>
            </label>
          )}
        </div>
      </section>

      {removing.length > 0 && (
        <div className="note warn">
          {count(removing.length, "app")} will be removed: {removing.map((i) => i.title).join(", ")}. Luna cannot reinstall them, the Microsoft Store can.
        </div>
      )}

      {report && !report.admin && locked > 0 && (
        <div className="clean-admin panel">
          <div className="row-text">
            <div className="row-title">{count(locked, "switch", "switches")} need administrator</div>
            <div className="muted small">They change settings shared by every account, or Windows services. Windows asks for permission, then Luna opens again on this page.</div>
          </div>
          <button type="button" className="btn" disabled={!!busy} onClick={restartAdmin}>
            Restart as administrator
          </button>
        </div>
      )}

      {after.length > 0 && (
        <div className="clean-admin panel">
          <div className="row-text">
            <div className="row-title">Some changes are not on screen yet</div>
            <div className="muted small">
              {[
                after.includes("explorer") && "Taskbar and File Explorer changes show after File Explorer restarts.",
                after.includes("signout") && "Some show after you sign out and back in.",
                after.includes("restart") && "Some need a restart of the PC.",
              ]
                .filter(Boolean)
                .join(" ")}
            </div>
          </div>
          {after.includes("explorer") ? (
            <button type="button" className="btn" disabled={!!busy} onClick={restartExplorer}>
              {busy === "explorer" ? "Restarting..." : "Restart File Explorer"}
            </button>
          ) : (
            <button type="button" className="btn ghost" onClick={() => setAfter([])}>
              Got it
            </button>
          )}
        </div>
      )}

      {errors.length > 0 && (
        <div className="note warn">
          <div>These did not go through:</div>
          <ul className="debloat-errors">
            {errors.map((e) => (
              <li key={e}>{e}</li>
            ))}
          </ul>
        </div>
      )}

      <label className="debloat-search">
        <Icon name="search" size={15} />
        <input className="input grow" type="search" placeholder="Search" aria-label="Search the switches" value={query} onChange={(e) => setQuery(e.target.value)} />
        <span className="muted small mono">{report ? `${shown.length} of ${items.length}` : ""}</span>
      </label>

      {!report ? (
        <p className="muted small">Reading the settings of this PC...</p>
      ) : shown.length === 0 ? (
        <p className="muted small">No switch matches "{query}".</p>
      ) : (
        <div className="xh-grid">
          {columns.map((column, c) => (
            <div className="zoom-side" key={c}>
              {column.map((g) => {
                const rows = shown.filter((i) => i.category === g.id);
                const ticked = rows.filter((i) => picked.has(i.id)).length;
                return (
                  <Panel key={g.id} title={g.title} subtitle={g.subtitle} right={<span className="muted small mono">{ticked} / {rows.length}</span>}>
                    <div className="bind-list">
                      {rows.map((i) => (
                        <DebloatRow key={i.id} item={i} on={picked.has(i.id)} disabled={!!busy} onChange={(v) => tick(i.id, v)} />
                      ))}
                    </div>
                  </Panel>
                );
              })}
            </div>
          ))}
        </div>
      )}

      <p className="muted small debloat-credits">
        The switches are the ones documented by the open source projects Win11Debloat (Raphire), WinUtil (Chris Titus Tech) and Sophia Script. Luna sets them with its own code and runs none of their scripts.
      </p>
    </div>
  );
}

function DebloatRow({ item, on, disabled, onChange }: { item: DebloatItem; on: boolean; disabled: boolean; onChange: (v: boolean) => void }) {
  const app = item.category === "apps";
  const gone = app && item.on;
  // Removed apps and things this PC does not have cannot be switched.
  const fixed = gone || !item.available || item.needsAdmin || (item.on && !item.reversible);
  const pending = !fixed && on !== item.on;
  return (
    <div className={`bind-row clean-row ${fixed ? "locked" : ""}`}>
      <div className="row-text">
        <div className="row-title">
          {item.title}
          {gone && <Chip>Not installed</Chip>}
          {!item.available && <Chip>Not on this PC</Chip>}
          {item.available && item.needsAdmin && <Chip tone="warn">Administrator</Chip>}
          {pending && <Chip tone="accent">{on ? (app ? "Will be removed" : "Will turn on") : "Will go back"}</Chip>}
        </div>
        <div className="muted small">
          {item.desc}
          {item.after === "signout" && " Shows after you sign out."}
          {item.after === "restart" && " Needs a restart."}
        </div>
      </div>
      <div className="clean-side">
        <span className="muted small debloat-level">{LEVEL_NAME[item.level] ?? ""}</span>
        <Toggle on={on} disabled={disabled || fixed} label={`${app ? "Remove" : "Apply"}: ${item.title}`} onChange={onChange} />
      </div>
    </div>
  );
}
