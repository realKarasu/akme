import { useCallback, useEffect, useRef, useState } from "react";
import type { HardwareReport, LiveReading, ThreadLive } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import {
  boardFacts,
  cacheLabel,
  cacheText,
  celsius,
  cpuFacts,
  cpuLiveFacts,
  gpuFacts,
  gpuLiveFacts,
  megabytes,
  mhz,
  moduleSpeed,
  moduleTitle,
  reportText,
  sensorText,
  volts,
  type Fact,
} from "../lib/hardware";
import { boardTitle, configLines, configText, gpuTitle, photoAsks } from "../lib/photos";
import { Icon } from "../components/Icon";
import { ProductPhoto } from "../components/ProductPhoto";
import { Chip, Panel } from "../components/ui";
import "./hardware.css";

/** How often the live values refresh while the page is open. */
const LIVE_MS = 1000;

export function HardwarePage() {
  const { toast } = useStore();
  const [report, setReport] = useState<HardwareReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [live, setLive] = useState<LiveReading | null>(null);
  const [busy, setBusy] = useState(false);
  const [installing, setInstalling] = useState(false);

  useEffect(() => {
    let gone = false;
    api
      .hardwareReport()
      .then((r) => !gone && setReport(r))
      .catch((e) => !gone && setError(errorText(e)));
    return () => {
      gone = true;
    };
  }, []);

  // Live values: one reading a second, only while this page is open and the window shows.
  // A reading starts after the last one came back, so slow sensors never pile up.
  const timer = useRef<number | null>(null);
  useEffect(() => {
    let running = false;
    let gone = false;
    const tick = async () => {
      timer.current = null;
      if (gone || document.hidden) return;
      running = true;
      try {
        const r = await api.hardwareLive();
        // Left while this reading ran: it may have opened the sensors again, close them.
        if (gone) api.hardwareStop().catch(() => {});
        else setLive(r);
      } catch {
        // A failed reading keeps the last values; the next tick tries again.
      }
      running = false;
      if (!gone && !document.hidden) timer.current = window.setTimeout(tick, LIVE_MS);
    };
    const onVisibility = () => {
      if (document.hidden) {
        if (timer.current) window.clearTimeout(timer.current);
        timer.current = null;
        api.hardwareStop().catch(() => {});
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
      api.hardwareStop().catch(() => {});
    };
  }, []);

  const copy = useCallback(async () => {
    if (!report) return;
    try {
      await navigator.clipboard.writeText(reportText(report, live));
      toast("Hardware report copied.", "good");
    } catch {
      toast("Windows did not let Akmē use the clipboard.", "bad");
    }
  }, [report, live, toast]);

  const restartAdmin = async () => {
    setBusy(true);
    try {
      await api.restartAdmin("hardware");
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

  const sensors = live?.sensors;
  const admin = report?.admin ?? false;

  return (
    <div className="page hw-page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Hardware</h1>
            {live && <Chip tone="accent">Live</Chip>}
          </div>
          <p className="muted">
            What is inside this PC: processor, motherboard, memory and graphics cards. Live values refresh every second while this page is open and stop when you leave it.
          </p>
        </div>
        <div className="hero-actions">
          <button type="button" className="btn" disabled={!report} onClick={copy}>
            <Icon name="copy" size={15} /> Copy as text
          </button>
        </div>
      </section>

      {sensors && sensors.state !== "ready" && sensors.state !== "unsupported" && (
        <div className="clean-admin panel">
          <div className="row-text">
            <div className="row-title">
              {sensors.state === "notAdmin" ? "Restart as administrator for temperatures and voltages" : sensors.state === "noDriver" ? "Processor temperatures and voltages" : "Processor sensors are off"}
            </div>
            <div className="muted small">
              {sensorText(sensors)}
              {sensors.state === "noDriver" && " PawnIO is a small signed driver that comes with Akmē. Installing it takes a few seconds."}
              {sensors.state === "notAdmin" && " Windows asks for permission, then Akmē opens again on this page."}
            </div>
          </div>
          <div className="hw-banner-actions">
            {sensors.state === "noDriver" && (
              <button type="button" className="btn primary" disabled={installing} onClick={installPawnio}>
                {installing ? "Installing PawnIO…" : "Install PawnIO"}
              </button>
            )}
            {!admin && (sensors.state === "notAdmin" || sensors.state === "noDriver") && (
              <button type="button" className="btn" disabled={busy} onClick={restartAdmin}>
                Restart as administrator
              </button>
            )}
          </div>
        </div>
      )}

      {error && (
        <Panel title="The hardware could not be read">
          <p className="muted small">{error}</p>
        </Panel>
      )}

      {!report && !error && (
        <Panel>
          <p className="muted small">Reading the hardware...</p>
        </Panel>
      )}

      {report && (
        <>
          <ConfigCard report={report} />
          <div className="hw-grid">
            <ProcessorPanel report={report} live={live} />
            <div className="zoom-side">
              <Panel title="Motherboard and BIOS">
                <div className="hw-part">
                  <ProductPhoto ask={photoAsks(report).board} kind="board" label={boardTitle(report) ?? "Motherboard"} />
                  <Facts facts={boardFacts(report)} />
                </div>
              </Panel>
              <MemoryPanel report={report} />
            </div>
          </div>
          {report.gpus.map((g, i) => {
            const l = live?.gpus.find((x) => x.luid === g.luid);
            const liveFacts = gpuLiveFacts(g, l).filter((f) => f[1]);
            return (
              <Panel key={g.luid} title={gpuTitle(g)} subtitle={g.integrated ? "Processor graphics" : "Graphics card"} right={l?.load != null && <span className="muted small mono">{Math.round(l.load)}%</span>}>
                <div className="hw-gpu">
                  <div className="hw-part">
                    <ProductPhoto ask={photoAsks(report).gpus[i] ?? null} kind="gpu" label={gpuTitle(g)} />
                    <Facts facts={gpuFacts(g)} />
                  </div>
                  {liveFacts.length > 0 ? <Facts facts={liveFacts} live /> : <p className="muted small">{live ? "Windows gives no live values for this card." : "Reading live values..."}</p>}
                </div>
              </Panel>
            );
          })}
        </>
      )}
    </div>
  );
}

function Facts({ facts, live = false }: { facts: Fact[]; live?: boolean }) {
  const kept = facts.filter((f): f is [string, string] => !!f[1]);
  return (
    <dl className={`hw-facts ${live ? "live" : ""}`}>
      {kept.map(([k, v]) => (
        <div key={k} className="hw-fact">
          <dt className="muted">{k}</dt>
          <dd className="mono">{v}</dd>
        </div>
      ))}
    </dl>
  );
}

function ProcessorPanel({ report, live }: { report: HardwareReport; live: LiveReading | null }) {
  const cpu = report.cpu;
  const c = live?.cpu;
  const temps = c?.coreTemps ?? [];
  const coreVolts = c?.coreVolts ?? [];
  const perCore = Math.max(temps.length, coreVolts.length);
  return (
    <Panel title="Processor" subtitle={cpu.name} right={c?.load != null && <span className="muted small mono">{Math.round(c.load)}%</span>}>
      <div className="hw-part">
        <ProductPhoto ask={photoAsks(report).cpu} kind="cpu" label={cpu.name} />
        <Facts facts={cpuFacts(cpu).filter(([k]) => k !== "Name")} />
      </div>
      {c && <Facts facts={cpuLiveFacts(live)} live />}
      {cpu.caches.length > 0 && (
        <>
          <h3 className="hw-sub">Caches</h3>
          <Facts facts={cpu.caches.map((x): Fact => [cacheLabel(x), cacheText(x)])} />
        </>
      )}
      {cpu.instructions.length > 0 && (
        <>
          <h3 className="hw-sub">Instructions</h3>
          <p className="hw-instructions mono small">{cpu.instructions.join(", ")}</p>
        </>
      )}
      {perCore > 0 && (
        <>
          <h3 className="hw-sub">Cores</h3>
          <Facts
            facts={Array.from({ length: perCore }, (_, i): Fact => [`Core ${i}`, [celsius(temps[i]), volts(coreVolts[i])].filter(Boolean).join(", ") || null])}
            live
          />
        </>
      )}
      {c && c.threads.length > 0 && (
        <>
          <h3 className="hw-sub">Load per thread</h3>
          <div className="hw-threads">
            {c.threads.map((t, i) => (
              <ThreadTile key={i} index={i} thread={t} />
            ))}
          </div>
        </>
      )}
    </Panel>
  );
}

function ThreadTile({ index, thread }: { index: number; thread: ThreadLive }) {
  const load = Math.max(0, Math.min(100, thread.load ?? 0));
  return (
    <div className="hw-thread" title={`Thread ${index}`}>
      <div className="hw-thread-top mono small">
        <span className="muted">{index}</span>
        <span>{thread.load == null ? "?" : `${Math.round(load)}%`}</span>
      </div>
      <div className="hw-bar">
        <div className="hw-fill" style={{ width: `${load}%` }} />
      </div>
      <div className="mono small muted">{mhz(thread.mhz) ?? ""}</div>
    </div>
  );
}

function MemoryPanel({ report }: { report: HardwareReport }) {
  const m = report.memory;
  const used = m.slots ? `${m.modules.length} of ${m.slots} slots used` : null;
  return (
    <Panel title="Memory" subtitle={used ?? undefined} right={<span className="muted small mono">{megabytes(m.totalMb)}</span>}>
      {m.modules.length === 0 ? (
        <p className="muted small">Windows gives no details on the memory modules.</p>
      ) : (
        <>
          <div className="hw-module-photo">
            <ProductPhoto ask={photoAsks(report).ram} kind="ram" label={photoAsks(report).ram?.model ?? "Memory"} />
          </div>
        <div className="bind-list">
          {m.modules.map((mod, i) => (
            <div key={i} className="bind-row hw-module">
              <div className="row-text">
                <div className="row-title">
                  {moduleTitle(mod, i)}
                  {mod.kind && <Chip>{mod.kind}</Chip>}
                </div>
                <div className="muted small">{[mod.maker, mod.partNumber].filter(Boolean).join(", ") || "Unknown maker"}</div>
              </div>
              <div className="hw-module-side mono">
                <span>{megabytes(mod.sizeMb)}</span>
                <span className="muted small">{moduleSpeed(mod) ?? ""}</span>
              </div>
            </div>
          ))}
        </div>
        </>
      )}
    </Panel>
  );
}

/** The configuration at a glance: board, processor, graphics and memory, with the board photo. */
function ConfigCard({ report }: { report: HardwareReport }) {
  const { toast } = useStore();
  const title = boardTitle(report);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(configText(report));
      toast("Configuration copied.", "good");
    } catch {
      toast("Windows did not let Akmē use the clipboard.", "bad");
    }
  };
  return (
    <Panel
      title={title ?? "This PC"}
      subtitle="Your configuration"
      right={
        <button type="button" className="btn small" onClick={copy}>
          <Icon name="copy" size={14} /> Copy
        </button>
      }
    >
      <div className="hw-config">
        <ProductPhoto ask={photoAsks(report).board} kind="board" label={title ?? "Motherboard"} size="large" />
        <dl className="hw-config-lines">
          {configLines(report).map(([k, v]) => (
            <div key={k} className="hw-fact">
              <dt className="muted">{k}</dt>
              <dd>{v}</dd>
            </div>
          ))}
        </dl>
      </div>
    </Panel>
  );
}
