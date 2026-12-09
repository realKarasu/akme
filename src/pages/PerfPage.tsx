import { useEffect, useRef, useState } from "react";
import type { CheckupProgress, LoadRun, PerfMode, PerfReport, Severity } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { count } from "../lib/format";
import { Icon } from "../components/Icon";
import { Chip, Panel, Segmented } from "../components/ui";
import { FindingRow } from "./CheckupPage";
import "./pc.css";

const MODES: { value: PerfMode; label: string; desc: string }[] = [
  { value: "quick", label: "Quick", desc: "Settings and wiring that cost frames. About 10 seconds." },
  { value: "standard", label: "Standard", desc: "Adds load tests of the processor, memory and graphics card. About 3 minutes. Close games and heavy programs first." },
  { value: "full", label: "Full", desc: "Adds a memory error test and a 20 minute stress that checks every result. About 30 minutes. The PC gets loud and warm, like in a demanding game." },
];
const SEVERITY: Record<Severity, string> = { problem: "Problems", warning: "Warnings", fine: "Fine" };
const ORDER: Severity[] = ["problem", "warning", "fine"];

// Kept while Akmē runs, so leaving the page and coming back does not lose the reports.
let lastReport: PerfReport | null = null;
let lastOther: { name: string; report: PerfReport } | null = null;
let running: Promise<PerfReport> | null = null;
let lastProgress: CheckupProgress | null = null;
let lastMode: PerfMode = "standard";

const when = (secs: number) => new Date(secs * 1000).toLocaleString("en-GB", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
const int = (v: number | null | undefined) => (v == null ? "" : Math.round(v).toLocaleString("en-US"));
const gb = (mb: number) => `${Math.round(mb / 1024)} GB`;
const yes = (v: boolean | null | undefined, on = "On", off = "Off") => (v == null ? "Unknown" : v ? on : off);

/** One line of the results. `n` and `better` mark numbers a gap between two PCs is measured on. */
interface Line {
  label: string;
  text: string;
  n?: number | null;
  better?: "high" | "low";
}

function loadText(l: LoadRun | null | undefined): string {
  if (!l) return "";
  const clock = l.startMhz != null && l.endMhz != null ? `${int(l.startMhz)} to ${int(l.endMhz)} MHz` : "";
  const temp = l.maxTemp != null ? `${int(l.maxTemp)} °C${l.maxHotspot != null ? ` (hotspot ${int(l.maxHotspot)} °C)` : ""}` : "";
  return [clock, temp, l.maxWatts != null && `${int(l.maxWatts)} W`, l.avgLoad != null && `${int(l.avgLoad)}% busy`].filter(Boolean).join(", ");
}

/** Everything a report holds, as sections of lines with the same labels on every PC. */
function sections(r: PerfReport): { title: string; lines: Line[] }[] {
  const m = r.machine;
  const s = r.scores;
  const gpu = m.gpus.find((g) => g.name === s?.gpuName) ?? m.gpus.find((g) => !g.integrated) ?? m.gpus[0];
  const speeds = [...new Set(m.ram.map((x) => `${x.configured ?? "?"} of ${x.rated ?? "?"} MT/s`))].join(", ");
  const out: { title: string; lines: Line[] }[] = [];
  if (s) {
    out.push({
      title: "Scores",
      lines: [
        { label: "Processor, one core", text: int(s.cpuSingle), n: s.cpuSingle, better: "high" },
        { label: "Processor, all cores", text: int(s.cpuMulti), n: s.cpuMulti, better: "high" },
        { label: "Memory read", text: s.memoryReadGbps != null ? `${s.memoryReadGbps.toFixed(1)} GB/s` : "", n: s.memoryReadGbps, better: "high" },
        { label: "Memory latency", text: s.memoryLatencyNs != null ? `${s.memoryLatencyNs.toFixed(0)} ns` : "", n: s.memoryLatencyNs, better: "low" },
        { label: "Graphics card", text: s.gpuGflops != null ? `${int(s.gpuGflops)} GFLOPS` : "", n: s.gpuGflops, better: "high" },
        { label: "Processor under load", text: loadText(s.cpuLoad), n: s.cpuLoad?.endMhz, better: "high" },
        { label: "Graphics under load", text: loadText(s.gpuLoad), n: s.gpuLoad?.endMhz, better: "high" },
        { label: "Graphics link under load", text: gpu?.loadLink ?? "" },
      ],
    });
  }
  const st = r.stability;
  if (st) {
    out.push({
      title: st.minutes ? `Stability, ${st.minutes} minutes` : "Stability",
      lines: [
        { label: "Processor errors", text: String(st.cpuErrors) },
        { label: "Memory errors", text: st.ramPasses ? `${st.ramErrors} in ${gb(st.ramTestedMb)}, ${count(st.ramPasses, "pass", "passes")}` : st.minutes ? "Not run" : String(st.ramErrors) },
        { label: "Graphics errors", text: String(st.gpuErrors) },
        { label: "Hardware errors logged", text: st.wheaNew == null ? (st.minutes ? "Unknown" : "") : String(st.wheaNew) },
        { label: "Processor during stress", text: loadText(st.cpuLoad) },
        { label: "Graphics during stress", text: loadText(st.gpuLoad) },
      ],
    });
  }
  out.push({
    title: "This PC",
    lines: [
      { label: "Processor", text: `${m.cpu} (${m.cores} cores, ${m.threads} threads)` },
      { label: "Motherboard", text: m.board },
      { label: "BIOS", text: m.bios },
      { label: "Windows", text: m.windows },
      { label: "Memory", text: `${gb(m.ramMb)}, ${m.ram.length}${m.ramSlots ? ` of ${m.ramSlots}` : ""} slots, ${speeds}` },
      { label: "Memory modules", text: [...new Set(m.ram.map((x) => x.part).filter(Boolean))].join(", ") },
      ...m.gpus.map((g, i): Line => ({ label: m.gpus.length > 1 ? `Graphics ${i + 1}` : "Graphics", text: [g.name, g.driver && `driver ${g.driver}`, g.integrated && "built in"].filter(Boolean).join(", ") })),
      { label: "Graphics link", text: gpu ? [gpu.link && `${gpu.link} at rest`, gpu.maxLink && `card can do ${gpu.maxLink}`].filter(Boolean).join(", ") : "" },
      ...m.screens.map((x, i): Line => ({ label: m.screens.length > 1 ? `Screen ${i + 1}` : "Screen", text: `${x.name || "Screen"}, ${x.width}x${x.height} at ${x.hz} Hz${x.maxHz > x.hz ? ` of ${x.maxHz}` : ""}` })),
    ],
  });
  out.push({
    title: "Settings",
    lines: [
      { label: "Power plan", text: [m.powerPlan, m.cpuMaxPercent != null && m.cpuMaxPercent < 100 && `processor capped at ${m.cpuMaxPercent}%`].filter(Boolean).join(", ") },
      ...(m.laptop ? [{ label: "Power source", text: m.onBattery ? "Battery" : "Plugged in" }] : []),
      { label: "Memory integrity", text: yes(m.hvci) },
      { label: "Virtualization security", text: yes(m.vbs, "Running", "Off") },
      { label: "Game Mode", text: yes(m.gameMode) },
      { label: "Background recording", text: yes(m.backgroundRecording) },
      { label: "GPU scheduling", text: m.hags == null ? "Default" : yes(m.hags) },
      { label: "Processor at rest", text: `${int(m.idleCpu)}%${m.busy.length ? `: ${m.busy.slice(0, 3).map((b) => `${b.name} ${int(b.cpu)}%`).join(", ")}` : ""}`, n: m.idleCpu, better: "low" },
      { label: "Hardware errors, 30 days", text: m.wheaMonth == null ? "Unknown" : String(m.wheaMonth) },
    ],
  });
  return out.map((x) => ({ ...x, lines: x.lines.filter((l) => l.text) }));
}

/** How a value compares with the other PC: "worse" past a 5% gap on scores, "diff" when text differs. */
function mark(a: Line | undefined, b: Line | undefined): "" | "worse" | "diff" {
  if (!a || !b) return a || b ? "diff" : "";
  if (a.better && a.n != null && b.n != null && b.n > 0) {
    const gap = (a.n - b.n) / b.n;
    if (a.better === "high" ? gap < -0.05 : gap > 0.05) return "worse";
    return "";
  }
  return a.text === b.text ? "" : "diff";
}

/** Rejects files that are not a performance report before the page reads them. */
function asReport(v: unknown): PerfReport | null {
  const r = v as PerfReport;
  if (!r || typeof r !== "object" || typeof r.at !== "number" || !r.machine || !Array.isArray(r.machine.gpus) || !Array.isArray(r.findings)) return null;
  try {
    sections(r);
    return r;
  } catch {
    return null;
  }
}

export function PerfPage() {
  const { toast } = useStore();
  const [report, setReport] = useState<PerfReport | null>(lastReport);
  const [other, setOther] = useState(lastOther);
  const [mode, setMode] = useState<PerfMode>(lastMode);
  const [progress, setProgress] = useState<CheckupProgress | null>(running ? lastProgress : null);
  const [busy, setBusy] = useState(!!running);
  const picker = useRef<HTMLInputElement>(null);

  const follow = async (job: Promise<PerfReport>) => {
    setBusy(true);
    try {
      setReport(await job);
    } catch (e) {
      toast(errorText(e), "bad");
    } finally {
      setBusy(false);
      setProgress(null);
    }
  };

  useEffect(() => {
    const off = api.onPerfProgress((p) => {
      lastProgress = p;
      setProgress(p);
    });
    if (running) follow(running);
    return off;
  }, []);

  const pick = (m: PerfMode) => {
    lastMode = m;
    setMode(m);
  };

  const run = () => {
    if (running) return;
    lastProgress = { step: 0, total: 1, label: "Starting" };
    setProgress(lastProgress);
    const job = api.perfRun(mode);
    running = job;
    job.then((r) => (lastReport = r)).catch(() => undefined).finally(() => (running = null));
    follow(job);
  };

  const stop = () => api.perfCancel().catch(() => undefined);

  const save = async () => {
    if (!report) return;
    const stamp = new Date(report.at * 1000).toISOString().slice(0, 16).replace(/[T:]/g, "-");
    try {
      const path = await api.perfSave(JSON.stringify(report, null, 2), stamp);
      toast(`Saved to ${path}`, "good");
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  const load = async (files: FileList | null) => {
    const file = files?.[0];
    if (picker.current) picker.current.value = "";
    if (!file) return;
    let r: PerfReport | null = null;
    try {
      r = asReport(JSON.parse(await file.text()));
    } catch {
      r = null;
    }
    if (!r) {
      toast("This file is not an Akmē performance report.", "bad");
      return;
    }
    lastOther = { name: file.name.replace(/\.json$/i, ""), report: r };
    setOther(lastOther);
  };

  const clearOther = () => {
    lastOther = null;
    setOther(null);
  };

  const main = report ?? other?.report ?? null;
  const second = report ? other?.report ?? null : null;
  const findings = main?.findings ?? [];
  const tally = (s: Severity) => findings.filter((f) => f.severity === s).length;
  const share = progress ? Math.round((progress.step / Math.max(1, progress.total)) * 100) : 0;
  const mainSections = main ? sections(main) : [];
  const secondSections = second ? sections(second) : [];
  const secondLine = (title: string, label: string) => secondSections.find((s) => s.title === title)?.lines.find((l) => l.label === label);
  const titles = [...new Set([...mainSections, ...secondSections].map((s) => s.title))];
  const versionGap = second && main && second.version !== main.version;

  return (
    <div className="page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Performance test</h1>
            {main && !busy && (
              <>
                {tally("problem") > 0 && <Chip tone="bad">{count(tally("problem"), "problem")}</Chip>}
                {tally("warning") > 0 && <Chip tone="warn">{count(tally("warning"), "warning")}</Chip>}
                {tally("problem") + tally("warning") === 0 && <Chip tone="good">All fine</Chip>}
              </>
            )}
          </div>
          <p className="muted">Finds what makes this PC slower than it should be: settings, wiring, clocks, heat and errors. Export the report and compare it with another PC.</p>
          <div className="perf-mode">
            <Segmented value={mode} options={MODES.map((m) => ({ value: m.value, label: m.label }))} onChange={pick} small />
            <span className="muted small">{MODES.find((m) => m.value === mode)?.desc}</span>
          </div>
          {(busy || main) && (
            <div className="clean-meter">
              <div className="clean-bar">
                <div className="clean-fill" style={{ width: busy ? `${share}%` : "100%" }} />
              </div>
              <span className="muted small mono">
                {busy
                  ? `${progress?.label ?? "Starting"}... ${progress?.step ?? 0} of ${progress?.total ?? 1}`
                  : report
                    ? `Last test ${when(report.at)}, ${report.mode}`
                    : `Report from ${other?.name}, ${when(main!.at)}`}
              </span>
            </div>
          )}
        </div>
        <div className="hero-actions">
          {busy ? (
            <button type="button" className="btn" onClick={stop}>
              <Icon name="close" size={15} /> Stop
            </button>
          ) : (
            <button type="button" className="btn primary" onClick={run}>
              <Icon name="sparkle" size={15} /> {report ? "Run again" : "Run test"}
            </button>
          )}
          <button type="button" className="btn ghost" disabled={!report || busy} onClick={save}>
            <Icon name="download" size={15} /> Export
          </button>
          <button type="button" className="btn ghost" disabled={busy} onClick={() => picker.current?.click()}>
            <Icon name="folder" size={15} /> Compare with a report
          </button>
          <input ref={picker} type="file" accept=".json,application/json" hidden onChange={(e) => load(e.target.files)} />
        </div>
      </section>

      {main && !busy && (
        <>
          {(main.gaps.length > 0 || (report && !report.admin)) && (
            <div className="pc-admin panel">
              <div className="row-text">
                <div className="row-title">{main.gaps.length ? "Not everything could be read" : "Some sensors need administrator rights"}</div>
                <div className="muted small">{main.gaps.length ? main.gaps.join(" ") : "Processor temperature and power are read only by an administrator."}</div>
              </div>
              {report && !report.admin && (
                <button type="button" className="btn" onClick={() => api.restartAdmin("perf").catch((e) => toast(errorText(e), "bad"))}>
                  Restart as administrator
                </button>
              )}
            </div>
          )}

          <div className="xh-grid">
            <div className="zoom-side">
              {ORDER.map((sev) => {
                const list = findings.filter((f) => f.severity === sev);
                if (!list.length) return null;
                return (
                  <Panel key={sev} title={SEVERITY[sev]} right={<Chip tone={sev === "problem" ? "bad" : sev === "warning" ? "warn" : "good"}>{list.length}</Chip>}>
                    {list.map((f, i) => (
                      <FindingRow key={`${f.id}-${i}`} f={f} />
                    ))}
                  </Panel>
                );
              })}
            </div>
            <div className="zoom-side">
              {second && (
                <div className="pc-admin panel">
                  <div className="row-text">
                    <div className="row-title">Compared with {other?.name}</div>
                    <div className="muted small">
                      {versionGap
                        ? `That report comes from Akmē ${second.version}, this one from ${main.version}: scores only compare between the same version.`
                        : "Red: more than 5% behind the other PC. Yellow: not the same."}
                    </div>
                  </div>
                  <button type="button" className="btn" onClick={clearOther}>
                    Close
                  </button>
                </div>
              )}
              {titles.map((title) => {
                const lines = mainSections.find((s) => s.title === title)?.lines ?? [];
                const extra = (secondSections.find((s) => s.title === title)?.lines ?? []).filter((l) => !lines.some((x) => x.label === l.label));
                return (
                  <Panel key={title} title={title}>
                    <table className="perf-table">
                      {second && (
                        <thead>
                          <tr>
                            <th />
                            <th>This PC</th>
                            <th>{other?.name}</th>
                          </tr>
                        </thead>
                      )}
                      <tbody>
                        {[...lines, ...extra].map((l) => {
                          const mine = lines.find((x) => x.label === l.label);
                          const theirs = second ? secondLine(title, l.label) : undefined;
                          return (
                            <tr key={l.label}>
                              <th scope="row">{l.label}</th>
                              <td className={second ? mark(mine, theirs) : ""}>{mine?.text ?? ""}</td>
                              {second && <td className={mark(theirs, mine) === "worse" ? "worse" : ""}>{theirs?.text ?? ""}</td>}
                            </tr>
                          );
                        })}
                      </tbody>
                    </table>
                  </Panel>
                );
              })}
            </div>
          </div>
        </>
      )}
    </div>
  );
}
