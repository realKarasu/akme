import { useEffect, useRef, useState, type MouseEvent, type PointerEvent } from "react";
import type { CurvePoint, FanFailure, FanInfo, FanMode, FanProfile, FanSettings, FansStatus, FanSource } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { curveAt, defaultProfile, floorOf } from "../lib/fansDemo";
import { Icon } from "../components/Icon";
import { Chip, Panel, Segmented, Select, Slider, Toggle } from "../components/ui";
import "./fans.css";

/** How often the fans refresh while the page is open. */
const LIVE_MS = 1000;

const MODES: { value: FanMode; label: string }[] = [
  { value: "auto", label: "Auto" },
  { value: "fixed", label: "Fixed" },
  { value: "curve", label: "Curve" },
];

const FAILURES: { value: FanFailure; label: string }[] = [
  { value: "full", label: "Run at full speed" },
  { value: "auto", label: "Give it back to the firmware" },
];

const BOARD_TEXT: Record<string, string> = {
  notAdmin: "Motherboard fans need Akmē to run as administrator. Graphics card fans still show below.",
  noDriver: "Motherboard fans need PawnIO, a small signed driver that comes with Akmē. Installing it takes a few seconds.",
  noModule: "The PawnIO module for the motherboard chip is missing from this copy of Akmē. Reinstalling Akmē puts it back.",
  noChip: "Akmē found no motherboard fan chip it knows. Only graphics card fans can be shown.",
  error: "The motherboard fan chip could not be read.",
};

export function FansPage() {
  const { toast } = useStore();
  const [status, setStatus] = useState<FansStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState<FanSettings | null>(null);
  const [dirty, setDirty] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [busy, setBusy] = useState(false);

  // One reading a second, only while the page is open and the window shows.
  const timer = useRef<number | null>(null);
  useEffect(() => {
    let running = false;
    let gone = false;
    const tick = async () => {
      timer.current = null;
      if (gone || document.hidden) return;
      running = true;
      try {
        const s = await api.fansStatus();
        if (gone) api.fansStop().catch(() => {});
        else {
          setStatus(s);
          setError(null);
          setDraft((d) => d ?? s.settings);
        }
      } catch (e) {
        if (!gone) setError(errorText(e));
      }
      running = false;
      if (!gone && !document.hidden) timer.current = window.setTimeout(tick, LIVE_MS);
    };
    const onVisibility = () => {
      if (document.hidden) {
        if (timer.current) window.clearTimeout(timer.current);
        timer.current = null;
      } else if (!timer.current && !running) {
        tick();
      }
    };
    tick();
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      gone = true;
      document.removeEventListener("visibilitychange", onVisibility);
      if (timer.current) window.clearTimeout(timer.current);
      api.fansStop().catch(() => {});
    };
  }, []);

  const profileOf = (id: string): FanProfile => draft?.fans.find((p) => p.id === id) ?? defaultProfile(id);

  const change = (id: string, patch: Partial<FanProfile>) => {
    setDraft((d) => {
      if (!d) return d;
      const current = d.fans.find((p) => p.id === id) ?? defaultProfile(id);
      const next = { ...current, ...patch };
      const fans = d.fans.some((p) => p.id === id) ? d.fans.map((p) => (p.id === id ? next : p)) : [...d.fans, next];
      return { ...d, fans };
    });
    setDirty(true);
  };

  const apply = async () => {
    if (!draft) return;
    setBusy(true);
    try {
      const s = await api.fansApply(draft);
      setStatus(s);
      setDraft(s.settings);
      setDirty(false);
      toast("Akmē now drives the fans with these settings.", "good");
    } catch (e) {
      toast(errorText(e), "bad");
    }
    setBusy(false);
  };

  const restoreAll = async () => {
    setBusy(true);
    try {
      await api.fansRestoreAll();
      setStatus(await api.fansStatus());
      toast("Every fan is back with the motherboard and the drivers.", "good");
    } catch (e) {
      toast(errorText(e), "bad");
    }
    setBusy(false);
  };

  const calibrate = async (id: string) => {
    try {
      await api.fansCalibrate(id);
      toast("Calibration started. It takes about half a minute.", "good");
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  const restartAdmin = async () => {
    setBusy(true);
    try {
      await api.restartAdmin("fans");
    } catch (e) {
      toast(errorText(e), "bad");
      setBusy(false);
    }
  };

  const installPawnio = async () => {
    setInstalling(true);
    try {
      await api.hardwareInstallPawnio();
      toast("PawnIO is installed.", "good");
    } catch (e) {
      toast(errorText(e), "bad");
    } finally {
      setInstalling(false);
    }
  };

  const board = status?.board;
  const groups = new Map<string, FanInfo[]>();
  for (const f of status?.fans ?? []) groups.set(f.group, [...(groups.get(f.group) ?? []), f]);
  const driving = !!status?.active && (status.settings.fans.some((p) => p.mode !== "auto") || status.fans.some((f) => f.controlled));

  return (
    <div className="page fans-page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Fans</h1>
            {driving ? <Chip tone="accent">Akmē drives fans</Chip> : status && <Chip>Firmware in charge</Chip>}
          </div>
          <p className="muted">
            Set how fast each motherboard and graphics card fan turns: left to the firmware, at a fixed speed, or following a temperature curve. Changes only take effect when you apply them.
          </p>
        </div>
        <div className="hero-actions">
          <button type="button" className="btn ghost" disabled={busy || !status} onClick={restoreAll}>
            <Icon name="reset" size={15} /> Restore all to auto
          </button>
          <button type="button" className="btn primary" disabled={busy || !draft || (!dirty && !!status?.active)} onClick={apply}>
            <Icon name="check" size={15} /> Apply
          </button>
        </div>
      </section>

      {board && board !== "ready" && (
        <div className="clean-admin panel">
          <div className="row-text">
            <div className="row-title">{board === "notAdmin" ? "Restart as administrator for motherboard fans" : "Motherboard fans are not available"}</div>
            <div className="muted small">
              {BOARD_TEXT[board]}
              {status?.boardDetail && ` ${status.boardDetail}`}
              {board === "notAdmin" && " Windows asks for permission, then Akmē opens again on this page."}
            </div>
          </div>
          <div className="hw-banner-actions">
            {board === "noDriver" && (
              <button type="button" className="btn primary" disabled={installing} onClick={installPawnio}>
                {installing ? "Installing PawnIO…" : "Install PawnIO"}
              </button>
            )}
            {!status?.admin && (board === "notAdmin" || board === "noDriver") && (
              <button type="button" className="btn" disabled={busy} onClick={restartAdmin}>
                Restart as administrator
              </button>
            )}
          </div>
        </div>
      )}

      <div className="fans-warning panel">
        <Icon name="info" size={18} />
        <p className="muted small">
          A fan that turns too slowly lets parts overheat. The processor fan never goes under 20% unless you force it, and other fans never stop unless you allow it. If a temperature stops answering, the fan runs at full speed or goes back to the firmware. Every fan goes back to the firmware when Akmē closes.
        </p>
      </div>

      {status && status.skipped.length > 0 && (
        <Panel title="Chips Akmē only reads" subtitle="Akmē never writes to a chip it does not know well.">
          <ul className="fans-skipped">
            {status.skipped.map((s) => (
              <li key={s.name} className="muted small">
                <strong>{s.name}</strong>: {s.reason}
              </li>
            ))}
          </ul>
        </Panel>
      )}

      {error && !status && (
        <Panel title="The fans could not be read">
          <p className="muted small">{error}</p>
        </Panel>
      )}

      {!status && !error && (
        <Panel>
          <p className="muted small">Looking for fans...</p>
        </Panel>
      )}

      {status && status.fans.length === 0 && (
        <Panel>
          <p className="muted small">Akmē found no fan it can read on this PC.</p>
        </Panel>
      )}

      {status && draft && (
        <>
          {[...groups.entries()].map(([group, fans]) => (
            <section key={group} className="fans-group">
              <h2 className="fans-group-title">{group}</h2>
              <div className="fans-grid">
                {fans.map((f) => (
                  <FanCard
                    key={f.id}
                    fan={f}
                    profile={profileOf(f.id)}
                    sources={status.sources}
                    calibrating={status.calibrating}
                    onChange={(patch) => change(f.id, patch)}
                    onCalibrate={() => calibrate(f.id)}
                  />
                ))}
              </div>
            </section>
          ))}

          <div className="fans-bottom">
            <Panel title="Temperatures" subtitle="What the curves can follow.">
              <ul className="fans-sources">
                {status.sources.map((s) => (
                  <li key={s.id}>
                    <span>{s.name}</span>
                    <span className="mono">{s.temp == null ? "No reading" : `${Math.round(s.temp)} °C`}</span>
                  </li>
                ))}
                {status.sources.length === 0 && <li className="muted small">No temperature is available.</li>}
              </ul>
            </Panel>
            <Panel title="At startup">
              <div className="row">
                <div className="row-text">
                  <div className="row-title">Apply these settings when Akmē starts</div>
                  <div className="muted small">Off by default. When it is off, the firmware keeps the fans until you press Apply.</div>
                </div>
                <div className="row-control">
                  <Toggle
                    on={draft.applyAtStartup}
                    label="Apply at startup"
                    onChange={(v) => {
                      setDraft({ ...draft, applyAtStartup: v });
                      setDirty(true);
                    }}
                  />
                </div>
              </div>
            </Panel>
          </div>
          {dirty && <p className="muted small fans-unsaved">You have changes that are not applied yet.</p>}
        </>
      )}
    </div>
  );
}

function FanCard({
  fan,
  profile,
  sources,
  calibrating,
  onChange,
  onCalibrate,
}: {
  fan: FanInfo;
  profile: FanProfile;
  sources: FanSource[];
  calibrating: string | null;
  onChange: (patch: Partial<FanProfile>) => void;
  onCalibrate: () => void;
}) {
  const board = fan.id.startsWith("board");
  const floor = floorOf(profile);
  const temps = profile.sources.map((id) => sources.find((s) => s.id === id)?.temp ?? null);
  const hottest = temps.length > 0 && temps.every((t) => t != null) ? Math.max(...(temps as number[])) : null;

  const toggleSource = (id: string) => {
    const has = profile.sources.includes(id);
    const next = has ? profile.sources.filter((s) => s !== id) : [...profile.sources, id];
    if (next.length > 0) onChange({ sources: next });
  };

  return (
    <section className={`panel fan-card ${fan.failed ? "failed" : ""}`}>
      <header className="fan-head">
        <div>
          <h3>{profile.label || fan.name}</h3>
          <div className="fan-chips">
            {fan.controlled && <Chip tone="accent">Driven by Akmē</Chip>}
            {fan.failed && <Chip tone="bad">Sensor failed</Chip>}
            {!fan.writable && <Chip tone="warn">Read only</Chip>}
            {calibrating === fan.id && <Chip tone="warn">Calibrating</Chip>}
          </div>
        </div>
        <div className="fan-live">
          <span className="fan-rpm mono">{fan.rpm == null ? "No RPM" : `${fan.rpm} RPM`}</span>
          <span className="muted small mono">{fan.percent == null ? "" : `${Math.round(fan.percent)}%`}</span>
        </div>
      </header>
      {fan.note && <p className="muted small">{fan.note}</p>}

      {fan.writable && (
        <>
          <Segmented small value={profile.mode} options={MODES} onChange={(mode) => onChange({ mode })} />

          {profile.mode === "auto" && <p className="muted small">The motherboard or the graphics driver sets this fan, as if Akmē were not there.</p>}

          {profile.mode === "fixed" && (
            <Slider label="Speed" value={profile.fixed} min={floor} max={100} def={50} unit="%" onChange={(fixed) => onChange({ fixed })} />
          )}

          {profile.mode === "curve" && (
            <>
              <CurveEditor points={profile.points} floor={floor} now={hottest} onChange={(points) => onChange({ points })} />
              <div className="fan-sources">
                <span className="muted small">Follows the hottest of</span>
                {sources.map((s) => (
                  <button
                    key={s.id}
                    type="button"
                    className={`fan-source ${profile.sources.includes(s.id) ? "on" : ""}`}
                    aria-pressed={profile.sources.includes(s.id)}
                    onClick={() => toggleSource(s.id)}
                  >
                    {s.name}
                    {s.temp != null && <span className="mono"> {Math.round(s.temp)} °C</span>}
                  </button>
                ))}
              </div>
              <Slider label="Hysteresis" value={profile.hysteresis} min={0} max={10} def={3} unit="°C" hint="A temperature has to fall this much before the fan slows down." onChange={(hysteresis) => onChange({ hysteresis })} />
              <Slider label="Largest change per second" value={profile.step} min={1} max={100} def={5} unit="%" onChange={(step) => onChange({ step })} />
              <div className="row">
                <div className="row-text">
                  <div className="row-title">If a temperature stops answering</div>
                </div>
                <div className="row-control">
                  <Select label="If a temperature stops answering" value={profile.onFailure} options={FAILURES} onChange={(onFailure) => onChange({ onFailure })} />
                </div>
              </div>
            </>
          )}

          {profile.mode !== "auto" && (
            <div className="fan-options">
              {board && (
                <div className="row">
                  <div className="row-text">
                    <div className="row-title">This header cools the processor</div>
                    <div className="muted small">Keeps the fan at 20% or more. Turn it off only for a case fan.</div>
                  </div>
                  <div className="row-control">
                    <Toggle on={profile.cpuFan} label="This header cools the processor" onChange={(cpuFan) => onChange({ cpuFan, forceZero: false })} />
                  </div>
                </div>
              )}
              {!profile.cpuFan && (
                <div className="row">
                  <div className="row-text">
                    <div className="row-title">Let the fan stop</div>
                    <div className="muted small">Allows 0%. Leave it off unless the fan is meant to stop when cool.</div>
                  </div>
                  <div className="row-control">
                    <Toggle on={profile.allowZero} label="Let the fan stop" onChange={(allowZero) => onChange({ allowZero })} />
                  </div>
                </div>
              )}
            </div>
          )}

          <div className="fan-foot">
            <button type="button" className="btn ghost small" disabled={calibrating != null} onClick={onCalibrate}>
              Calibrate
            </button>
            {fan.calibration.length > 0 && (
              <span className="muted small mono">{fan.calibration.map(([d, r]) => `${Math.round(d)}%: ${Math.round(r)}`).join("  ")}</span>
            )}
          </div>
        </>
      )}
    </section>
  );
}

// Curve editor geometry, in SVG units.
const W = 320;
const H = 180;
const PAD = { l: 34, r: 10, t: 10, b: 24 };
const T_MIN = 20;
const T_MAX = 100;

const x = (temp: number) => PAD.l + ((temp - T_MIN) / (T_MAX - T_MIN)) * (W - PAD.l - PAD.r);
const y = (pct: number) => PAD.t + (1 - pct / 100) * (H - PAD.t - PAD.b);
const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** Temperature to speed curve with draggable points. Double click adds a point, double click on a point removes it. */
function CurveEditor({ points, floor, now, onChange }: { points: CurvePoint[]; floor: number; now: number | null; onChange: (p: CurvePoint[]) => void }) {
  const svg = useRef<SVGSVGElement | null>(null);
  const [drag, setDrag] = useState<number | null>(null);
  const sorted = [...points].sort((a, b) => a.temp - b.temp);

  const toValue = (e: { clientX: number; clientY: number }): CurvePoint | null => {
    const el = svg.current;
    if (!el) return null;
    const r = el.getBoundingClientRect();
    const sx = ((e.clientX - r.left) / r.width) * W;
    const sy = ((e.clientY - r.top) / r.height) * H;
    const temp = T_MIN + ((sx - PAD.l) / (W - PAD.l - PAD.r)) * (T_MAX - T_MIN);
    const pct = (1 - (sy - PAD.t) / (H - PAD.t - PAD.b)) * 100;
    return { temp: Math.round(clamp(temp, T_MIN, T_MAX)), percent: Math.round(clamp(pct, 0, 100)) };
  };

  const move = (e: PointerEvent) => {
    if (drag == null) return;
    const v = toValue(e);
    if (!v) return;
    const lo = drag > 0 ? sorted[drag - 1].temp + 1 : T_MIN;
    const hi = drag < sorted.length - 1 ? sorted[drag + 1].temp - 1 : T_MAX;
    const next = sorted.map((p, i) => (i === drag ? { temp: clamp(v.temp, lo, hi), percent: v.percent } : p));
    onChange(next);
  };

  const add = (e: MouseEvent) => {
    const v = toValue(e);
    if (!v || sorted.some((p) => p.temp === v.temp) || sorted.length >= 8) return;
    onChange([...sorted, v].sort((a, b) => a.temp - b.temp));
  };

  const remove = (i: number) => {
    if (sorted.length <= 2) return;
    onChange(sorted.filter((_, j) => j !== i));
  };

  const line = sorted.map((p) => `${x(p.temp)},${y(Math.max(p.percent, floor))}`);
  const path = sorted.length > 0 ? `M${x(T_MIN)},${y(Math.max(sorted[0].percent, floor))} L${line.join(" L")} L${x(T_MAX)},${y(Math.max(sorted[sorted.length - 1].percent, floor))}` : "";

  return (
    <div className="curve">
      <svg
        ref={svg}
        viewBox={`0 0 ${W} ${H}`}
        className="curve-svg"
        role="img"
        aria-label="Fan curve: temperature to speed"
        onPointerMove={move}
        onPointerUp={() => setDrag(null)}
        onPointerLeave={() => setDrag(null)}
        onDoubleClick={add}
      >
        {[0, 25, 50, 75, 100].map((p) => (
          <g key={`p${p}`}>
            <line className="curve-grid" x1={PAD.l} x2={W - PAD.r} y1={y(p)} y2={y(p)} />
            <text className="curve-axis" x={PAD.l - 6} y={y(p) + 3} textAnchor="end">
              {p}%
            </text>
          </g>
        ))}
        {[20, 40, 60, 80, 100].map((t) => (
          <g key={`t${t}`}>
            <line className="curve-grid" x1={x(t)} x2={x(t)} y1={PAD.t} y2={H - PAD.b} />
            <text className="curve-axis" x={x(t)} y={H - 8} textAnchor="middle">
              {t}°
            </text>
          </g>
        ))}
        {floor > 0 && <rect className="curve-floor" x={PAD.l} y={y(floor)} width={W - PAD.l - PAD.r} height={y(0) - y(floor)} />}
        {now != null && (
          <>
            <line className="curve-now" x1={x(clamp(now, T_MIN, T_MAX))} x2={x(clamp(now, T_MIN, T_MAX))} y1={PAD.t} y2={H - PAD.b} />
            <circle className="curve-now-dot" cx={x(clamp(now, T_MIN, T_MAX))} cy={y(Math.max(curveAt(sorted, now), floor))} r={3} />
          </>
        )}
        <path className="curve-line" d={path} />
        {sorted.map((p, i) => (
          <circle
            key={i}
            className={`curve-point ${drag === i ? "dragging" : ""}`}
            cx={x(p.temp)}
            cy={y(p.percent)}
            r={6}
            tabIndex={0}
            aria-label={`${p.temp} degrees, ${p.percent}%`}
            onPointerDown={(e) => {
              (e.target as Element).setPointerCapture?.(e.pointerId);
              setDrag(i);
            }}
            onDoubleClick={(e) => {
              e.stopPropagation();
              remove(i);
            }}
            onKeyDown={(e) => {
              const d = e.shiftKey ? 5 : 1;
              const lo = i > 0 ? sorted[i - 1].temp + 1 : T_MIN;
              const hi = i < sorted.length - 1 ? sorted[i + 1].temp - 1 : T_MAX;
              let q: CurvePoint | null = null;
              if (e.key === "ArrowUp") q = { ...p, percent: clamp(p.percent + d, 0, 100) };
              if (e.key === "ArrowDown") q = { ...p, percent: clamp(p.percent - d, 0, 100) };
              if (e.key === "ArrowRight") q = { ...p, temp: clamp(p.temp + d, lo, hi) };
              if (e.key === "ArrowLeft") q = { ...p, temp: clamp(p.temp - d, lo, hi) };
              if (e.key === "Delete" || e.key === "Backspace") {
                e.preventDefault();
                remove(i);
                return;
              }
              if (q) {
                e.preventDefault();
                onChange(sorted.map((o, j) => (j === i ? q : o)));
              }
            }}
          />
        ))}
      </svg>
      <p className="muted small">Drag a point to move it. Double click the chart to add a point, double click a point to remove it. The shaded band is the lowest speed this fan may run at.</p>
    </div>
  );
}
