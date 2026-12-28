import { useEffect, useRef, useState } from "react";
import type { AutoclickSettings, AutoclickStatus, ClickAction, ClickButton, ClickLocation, ClickTrigger } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { count } from "../lib/format";
import { BindButton, useBindRecorder } from "../components/BindButton";
import { Icon } from "../components/Icon";
import { Chip, Panel, Row, Segmented, Slider, Toggle } from "../components/ui";
import "./autoclicker.css";

const CPS_STEPS = [5, 10, 12, 20, 50];
const LIMIT_STEPS = [0, 50, 100, 500, 1000];

export function AutoClickerPage() {
  const { settings, update, toast } = useStore();
  const rec = useBindRecorder();
  const cfg = settings.autoclick;
  const bind = settings.binds.autoclick;

  const [status, setStatus] = useState<AutoclickStatus>({ active: false, held: false, countdownMs: 0, clicks: 0, cps: 0 });
  const [pickLeft, setPickLeft] = useState<number | null>(null);
  const [padClicks, setPadClicks] = useState(0);
  const pickTimer = useRef<number | null>(null);

  const set = (patch: Partial<AutoclickSettings>) =>
    update((s) => ({ ...s, autoclick: { ...s.autoclick, ...patch } }));

  useEffect(() => {
    api.autoclickStatus().then(setStatus).catch(() => {});
    return api.onAutoclickStatus(setStatus);
  }, []);

  useEffect(() => {
    return () => {
      if (pickTimer.current !== null) window.clearInterval(pickTimer.current);
    };
  }, []);

  const nominalCps = Math.round((1000 / Math.max(1, cfg.intervalMs)) * 10) / 10;
  const sliderCps = Math.min(100, Math.max(1, Math.round(1000 / Math.max(1, cfg.intervalMs))));

  const startOrStop = async (withDelay: boolean) => {
    try {
      const next = await api.autoclickSet(!status.active, !status.active && withDelay ? 3000 : 0);
      setStatus(next);
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  const pickSpot = () => {
    if (pickTimer.current !== null) {
      window.clearInterval(pickTimer.current);
      pickTimer.current = null;
      setPickLeft(null);
      return;
    }
    let remaining = 3;
    setPickLeft(remaining);
    pickTimer.current = window.setInterval(async () => {
      remaining -= 1;
      if (remaining > 0) {
        setPickLeft(remaining);
        return;
      }
      if (pickTimer.current !== null) window.clearInterval(pickTimer.current);
      pickTimer.current = null;
      setPickLeft(null);
      try {
        const [x, y] = await api.autoclickCursor();
        set({ location: "fixed", x, y });
        toast(`Spot saved at ${x}, ${y}.`, "good");
      } catch (e) {
        toast(errorText(e), "bad");
      }
    }, 1000);
  };

  const badge = status.active
    ? status.countdownMs > 0
      ? { tone: "warn" as const, text: `Starting in ${(status.countdownMs / 1000).toFixed(1)}s` }
      : { tone: "good" as const, text: status.held ? `Held · ${status.cps || nominalCps} CPS` : `Clicking · ${status.cps || nominalCps} CPS` }
    : bind
      ? { tone: "accent" as const, text: `${bind.label} (${cfg.trigger === "hold" ? "hold" : "toggle"})` }
      : { tone: "warn" as const, text: "No shortcut set" };

  return (
    <div className="page ac-page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Auto Clicker</h1>
            <Chip tone={badge.tone}>{badge.text}</Chip>
          </div>
          <p className="muted">
            Clicks at a steady or randomised pace on any mouse button. Trigger it anywhere with a shortcut — toggle or hold — and press your shortcut or Esc at any time to stop.
          </p>
        </div>
        <div className="hero-actions ac-hero-actions">
          {status.active ? (
            <button type="button" className="btn primary" onClick={() => startOrStop(false)}>
              <Icon name="power" size={15} /> Stop clicking
            </button>
          ) : (
            <button type="button" className="btn primary" onClick={() => startOrStop(true)}>
              <Icon name="mouse" size={15} /> Start in 3s
            </button>
          )}
        </div>
      </section>

      <div className="ac-stats">
        <div className="panel ac-stat">
          <span className="muted small">State</span>
          <strong>{status.active ? (status.countdownMs > 0 ? "Countdown" : "Active") : "Idle"}</strong>
        </div>
        <div className="panel ac-stat">
          <span className="muted small">Clicks this run</span>
          <strong className="mono">{status.clicks.toLocaleString("en-US")}</strong>
        </div>
        <div className="panel ac-stat">
          <span className="muted small">Target rate</span>
          <strong className="mono">{nominalCps >= 1 ? `${nominalCps} CPS` : `${(cfg.intervalMs / 1000).toFixed(1)}s`}</strong>
        </div>
        <div className="panel ac-stat">
          <span className="muted small">Interval</span>
          <strong className="mono">
            {cfg.intervalMs} ms{cfg.jitterMs > 0 ? ` ± ${cfg.jitterMs} ms` : ""}
          </strong>
        </div>
      </div>

      <div className="ac-grid">
        <Panel title="Trigger & button" subtitle="Works in game and in other apps while Akmē stays in the background.">
          <Row title="Shortcut" desc={cfg.trigger === "hold" ? "Hold the key or mouse button to click; let go to stop." : "Press once to start clicking, press again (or Esc) to stop."}>
            <BindButton slot={{ key: "autoclick" }} rec={rec} />
          </Row>
          <Row title="Mode" desc="Toggle keeps going hands-free; Hold only clicks while pressed.">
            <Segmented<ClickTrigger>
              small
              value={cfg.trigger}
              options={[
                { value: "toggle", label: "Toggle" },
                { value: "hold", label: "Hold" },
              ]}
              onChange={(trigger) => set({ trigger })}
            />
          </Row>
          <Row title="Mouse button" desc="Which mouse button Akmē presses.">
            <Segmented<ClickButton>
              small
              value={cfg.button}
              options={[
                { value: "left", label: "Left" },
                { value: "right", label: "Right" },
                { value: "middle", label: "Middle" },
              ]}
              onChange={(button) => set({ button })}
            />
          </Row>
          <Row title="Click type" desc="One click or a rapid double-click on every cycle.">
            <Segmented<ClickAction>
              small
              value={cfg.action}
              options={[
                { value: "single", label: "Single" },
                { value: "double", label: "Double" },
              ]}
              onChange={(action) => set({ action })}
            />
          </Row>
          <Row title="Pause inside Akmē" desc="Holds off clicking whenever Akmē's own window is in front, so you can change sliders safely.">
            <Toggle label="Pause inside Akmē" on={cfg.skipAkme} onChange={(skipAkme) => set({ skipAkme })} />
          </Row>
        </Panel>

        <Panel title="Speed & rhythm" subtitle="Set clicks per second for fast clicking, or type any interval in milliseconds.">
          <Slider
            label="Clicks per second"
            value={sliderCps}
            min={1}
            max={100}
            step={1}
            def={10}
            unit="CPS"
            onChange={(cps) => set({ intervalMs: Math.max(1, Math.round(1000 / cps)) })}
          />
          <div className="zoom-steps ac-steps">
            {CPS_STEPS.map((cps) => {
              const ms = Math.round(1000 / cps);
              return (
                <button key={cps} type="button" className={`pill ${cfg.intervalMs === ms ? "active" : ""}`} onClick={() => set({ intervalMs: ms })}>
                  {cps} CPS
                </button>
              );
            })}
          </div>

          <Row title="Exact interval (ms)" desc="From 1 ms (1,000 CPS cap) up to 60,000 ms (1 click a minute).">
            <input
              className="input ac-num mono"
              type="number"
              min={1}
              max={60000}
              aria-label="Exact interval in milliseconds"
              value={cfg.intervalMs}
              onChange={(e) => {
                const v = parseInt(e.target.value, 10);
                if (Number.isFinite(v)) set({ intervalMs: Math.min(60000, Math.max(1, v)) });
              }}
            />
          </Row>

          <Slider
            label="Random jitter"
            value={Math.min(250, cfg.jitterMs)}
            min={0}
            max={250}
            step={1}
            def={0}
            unit="ms"
            onChange={(jitterMs) => set({ jitterMs })}
          />
          <Slider
            label="Press duration"
            value={Math.min(120, cfg.holdMs)}
            min={1}
            max={120}
            step={1}
            def={12}
            unit="ms"
            onChange={(holdMs) => set({ holdMs })}
          />
        </Panel>

        <Panel title="Position & repeat limit" subtitle="Follow your pointer or lock onto a fixed screen coordinate.">
          <Row title="Click location" desc="Follow the mouse pointer or move to a saved screen position.">
            <Segmented<ClickLocation>
              small
              value={cfg.location}
              options={[
                { value: "cursor", label: "Current cursor" },
                { value: "fixed", label: "Fixed spot" },
              ]}
              onChange={(location) => set({ location })}
            />
          </Row>

          {cfg.location === "fixed" && (
            <div className="ac-coords">
              <label className="ac-coord">
                <span className="muted small">X (px)</span>
                <input
                  className="input mono"
                  type="number"
                  value={cfg.x}
                  onChange={(e) => {
                    const x = parseInt(e.target.value, 10);
                    if (Number.isFinite(x)) set({ x });
                  }}
                />
              </label>
              <label className="ac-coord">
                <span className="muted small">Y (px)</span>
                <input
                  className="input mono"
                  type="number"
                  value={cfg.y}
                  onChange={(e) => {
                    const y = parseInt(e.target.value, 10);
                    if (Number.isFinite(y)) set({ y });
                  }}
                />
              </label>
              <button type="button" className="btn ghost" onClick={pickSpot}>
                <Icon name="target" size={15} /> {pickLeft !== null ? `Point now (${pickLeft}s)...` : "Pick spot (3s)"}
              </button>
            </div>
          )}

          <Row title="Stop after" desc={cfg.limit === 0 ? "Keeps clicking until you stop it." : `Stops by itself after ${count(cfg.limit, "click")}.`}>
            <input
              className="input ac-num mono"
              type="number"
              min={0}
              max={10000000}
              aria-label="Maximum clicks (0 for unlimited)"
              value={cfg.limit}
              onChange={(e) => {
                const v = parseInt(e.target.value, 10);
                if (Number.isFinite(v) && v >= 0) set({ limit: Math.min(10000000, v) });
              }}
            />
          </Row>
          <div className="zoom-steps ac-steps">
            {LIMIT_STEPS.map((n) => (
              <button key={n} type="button" className={`pill ${cfg.limit === n ? "active" : ""}`} onClick={() => set({ limit: n })}>
                {n === 0 ? "Unlimited" : `${n}`}
              </button>
            ))}
          </div>
        </Panel>

        <Panel
          title="Click test pad"
          subtitle="Try your button or turn off 'Pause inside Akmē' to watch clicks land here."
          right={
            padClicks > 0 && (
              <button type="button" className="btn small ghost" onClick={() => setPadClicks(0)}>
                Reset
              </button>
            )
          }
        >
          <button
            type="button"
            className="ac-pad"
            onMouseDown={(e) => {
              e.preventDefault();
              setPadClicks((n) => n + 1);
            }}
            onContextMenu={(e) => e.preventDefault()}
          >
            <Icon name="mouse" size={22} />
            <strong>{count(padClicks, "click")}</strong>
            <span className="muted small">Left, middle and right clicks all count here</span>
          </button>
        </Panel>
      </div>
    </div>
  );
}
