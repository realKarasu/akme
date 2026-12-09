import { useEffect, useState, type ReactNode } from "react";
import type { CheckupProgress, CheckupReport, Finding, Inventory, Severity } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { count, fileSize } from "../lib/format";
import { Icon } from "../components/Icon";
import { Chip, Panel } from "../components/ui";
import "./pc.css";

const SEVERITY: Record<Severity, { label: string; tone: "bad" | "warn" | "good" }> = {
  problem: { label: "Problem", tone: "bad" },
  warning: { label: "Warning", tone: "warn" },
  fine: { label: "Fine", tone: "good" },
};
const ORDER: Severity[] = ["problem", "warning", "fine"];

// Kept while Akmē runs, so leaving the page and coming back does not lose the report.
let lastReport: CheckupReport | null = null;
let running: Promise<CheckupReport> | null = null;
let lastProgress: CheckupProgress | null = null;

const day = (secs: number) => new Date(secs * 1000).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" });
const when = (secs: number) => new Date(secs * 1000).toLocaleString("en-GB", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

function uptime(secs: number): string {
  const d = Math.floor(secs / 86400);
  const h = Math.floor((secs % 86400) / 3600);
  return d > 0 ? `${count(d, "day")}, ${count(h, "hour")}` : count(h, "hour");
}

function speed(bits: number | null): string {
  if (!bits) return "";
  return bits >= 1e9 ? `${(bits / 1e9).toFixed(1).replace(/\.0$/, "")} Gb/s` : `${Math.round(bits / 1e6)} Mb/s`;
}

/** Each part of the inventory as label and text, used by the page and by the copied report. */
function sections(inv: Inventory): { title: string; rows: [string, string][] }[] {
  const w = inv.windows;
  const m = inv.memory;
  const sticks = m.modules.length
    ? `${m.modules.length}${m.slots ? ` of ${m.slots} slots` : ""}, ${[...new Set(m.modules.map((s) => `${s.configured || s.speed} MT/s`))].join(" and ")}`
    : "";
  const av = inv.antivirus;
  const parts: { title: string; rows: [string, string][] }[] = [
    {
      title: "This PC",
      rows: [
        ["Windows", [w.edition, w.version, w.build && `build ${w.build}`].filter(Boolean).join(", ")],
        ["Activated", w.activated === null ? "Unknown" : w.activated ? "Yes" : "No"],
        ["Model", [w.manufacturer, w.model].filter(Boolean).join(" ")],
        ["Processor", inv.cpu.name ? `${inv.cpu.name} (${inv.cpu.cores} cores, ${inv.cpu.threads} threads)` : ""],
        ["Memory", m.total ? `${fileSize(m.total)}, ${fileSize(m.used)} in use${sticks ? `. ${sticks}` : ""}` : ""],
        ["Graphics", inv.gpus.map((g) => `${g.name}, driver ${g.driverVersion}${g.driverDate ? ` from ${day(g.driverDate)}` : ""}`).join("; ")],
        ["Screens", inv.monitors.join(", ")],
        ["On for", uptime(w.uptimeSecs)],
      ],
    },
    {
      title: "Storage",
      rows: [
        ...inv.disks.map((d): [string, string] => [
          d.model || "Disk",
          [d.kind !== "Unknown" && d.kind, fileSize(d.size), d.health, d.wear !== null && `${d.wear}% worn`, d.powerOnHours !== null && `${d.powerOnHours.toLocaleString("en-US")} hours`, d.readErrors ? `${d.readErrors} read errors` : ""]
            .filter(Boolean)
            .join(", "),
        ]),
        ...inv.volumes.map((v): [string, string] => [
          `${v.letter}${v.label ? ` ${v.label}` : ""}`,
          `${fileSize(v.free)} free of ${fileSize(v.size)}${v.system ? ", Windows" : ""}`,
        ]),
      ],
    },
    {
      title: "Network and sound",
      rows: [
        ...inv.network.map((n): [string, string] => [n.name, [speed(n.speed), n.ips.join(", "), n.dns.length ? `DNS ${n.dns.join(", ")}` : ""].filter(Boolean).join(". ")]),
        ["Sound", inv.audio.join(", ")],
      ],
    },
    {
      title: "Protection and settings",
      rows: [
        ["Antivirus", av === null ? "Unknown" : av.length ? av.map((a) => `${a.name}: ${a.enabled ? "on" : "off"}${a.upToDate ? "" : ", out of date"}`).join("; ") : "None"],
        ["Firewall", [...inv.firewall.map((f) => `${f.name} ${f.on ? "on" : "off"}`), ...inv.otherFirewalls].join(", ")],
        ["Last update", inv.lastUpdate ? day(inv.lastUpdate) : "Unknown"],
        ["Restart waiting", inv.pendingReboot.length ? inv.pendingReboot.join(" ") : "No"],
        ["Power plan", inv.powerPlan?.name ?? ""],
        ["Page file", inv.pageFile === null ? "" : inv.pageFile ? "On" : "Off"],
        ["Programs", `${inv.programs} installed, ${inv.startup} start with Windows`],
      ],
    },
    {
      title: "Last 30 days",
      rows: [
        ["Blue screens", inv.bugchecks.length ? inv.bugchecks.map((b) => `${when(b.time)} (${b.code})`).join(", ") : "None"],
        ["Crash dumps", String(inv.minidumps)],
        ["Program crashes", inv.appCrashes.length ? inv.appCrashes.map((a) => `${a.app} ${a.count}x`).join(", ") : "None"],
        ["Device errors", inv.deviceErrors.length ? inv.deviceErrors.map((d) => `${d.name} (code ${d.code})`).join(", ") : "None"],
      ],
    },
  ];
  return parts.map((s) => ({ ...s, rows: s.rows.filter(([, v]) => v) }));
}

function reportText(r: CheckupReport): string {
  const out = [`Akmē checkup, ${when(r.at)}`, ""];
  for (const sev of ORDER) {
    const list = r.findings.filter((f) => f.severity === sev);
    if (!list.length) continue;
    out.push(`${SEVERITY[sev].label}s`);
    for (const f of list) {
      out.push(`- ${f.title}. ${f.detail}`);
      if (f.action) out.push(`  What to do: ${f.action}`);
    }
    out.push("");
  }
  for (const s of sections(r.inventory)) {
    out.push(s.title);
    for (const [k, v] of s.rows) out.push(`  ${k}: ${v}`);
    out.push("");
  }
  if (r.inventory.gaps.length) out.push("Not read", ...r.inventory.gaps.map((g) => `  ${g}`));
  return out.join("\n").trim();
}

export function CheckupPage() {
  const { toast } = useStore();
  const [report, setReport] = useState<CheckupReport | null>(lastReport);
  const [progress, setProgress] = useState<CheckupProgress | null>(running ? lastProgress : null);
  const [busy, setBusy] = useState(!!running);

  const follow = async (job: Promise<CheckupReport>) => {
    setBusy(true);
    try {
      const r = await job;
      setReport(r);
    } catch (e) {
      toast(errorText(e), "bad");
    } finally {
      setBusy(false);
      setProgress(null);
    }
  };

  useEffect(() => {
    const off = api.onCheckupProgress((p) => {
      lastProgress = p;
      setProgress(p);
    });
    if (running) follow(running);
    return off;
  }, []);

  const run = () => {
    if (running) return;
    lastProgress = { step: 0, total: 8, label: "Starting" };
    setProgress(lastProgress);
    const job = api.checkupRun();
    running = job;
    job.then((r) => (lastReport = r)).catch(() => undefined).finally(() => (running = null));
    follow(job);
  };

  const copy = async () => {
    if (!report) return;
    try {
      await navigator.clipboard.writeText(reportText(report));
      toast("Report copied.", "good");
    } catch {
      toast("The clipboard is not available.", "bad");
    }
  };

  const restartAdmin = async () => {
    try {
      await api.restartAdmin("checkup");
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  const findings = report?.findings ?? [];
  const tally = (s: Severity) => findings.filter((f) => f.severity === s).length;
  const share = progress ? Math.round((progress.step / Math.max(1, progress.total)) * 100) : 0;

  return (
    <div className="page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Checkup</h1>
            {report && !busy && (
              <>
                {tally("problem") > 0 && <Chip tone="bad">{count(tally("problem"), "problem")}</Chip>}
                {tally("warning") > 0 && <Chip tone="warn">{count(tally("warning"), "warning")}</Chip>}
                {tally("problem") + tally("warning") === 0 && <Chip tone="good">All fine</Chip>}
              </>
            )}
          </div>
          <p className="muted">Reads this PC and points out what needs care, with what to do. Nothing is changed. It takes a few seconds.</p>
          {(busy || report) && (
            <div className="clean-meter">
              <div className="clean-bar">
                <div className="clean-fill" style={{ width: busy ? `${share}%` : "100%" }} />
              </div>
              <span className="muted small mono">
                {busy ? `${progress?.label ?? "Starting"}... ${progress?.step ?? 0} of ${progress?.total ?? 8}` : `Last checkup ${report ? when(report.at) : ""}`}
              </span>
            </div>
          )}
        </div>
        <div className="hero-actions">
          <button type="button" className="btn primary" disabled={busy} onClick={run}>
            <Icon name="sparkle" size={15} /> {busy ? "Checking..." : report ? "Run again" : "Run checkup"}
          </button>
          <button type="button" className="btn ghost" disabled={!report || busy} onClick={copy}>
            <Icon name="copy" size={15} /> Copy report
          </button>
        </div>
      </section>

      {report && !busy && (
        <>
          {report.inventory.gaps.length > 0 && (
            <div className="pc-admin panel">
              <div className="row-text">
                <div className="row-title">Not everything could be read</div>
                <div className="muted small">{report.inventory.gaps.join(" ")}</div>
              </div>
              {!report.admin && (
                <button type="button" className="btn" onClick={restartAdmin}>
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
                  <Panel key={sev} title={`${SEVERITY[sev].label}s`} right={<Chip tone={SEVERITY[sev].tone}>{list.length}</Chip>}>
                    {list.map((f) => (
                      <FindingRow key={f.id} f={f} />
                    ))}
                  </Panel>
                );
              })}
            </div>
            <div className="zoom-side">
              {sections(report.inventory).map((s) => (
                <Panel key={s.title} title={s.title}>
                  <dl className="inv-list">
                    {s.rows.map(([k, v], i) => (
                      <Pair key={`${k}-${i}`} k={k} v={v} />
                    ))}
                  </dl>
                </Panel>
              ))}
            </div>
          </div>
        </>
      )}
    </div>
  );
}

export function FindingRow({ f }: { f: Finding }) {
  return (
    <div className={`finding ${f.severity}`}>
      <span className="finding-dot" aria-hidden />
      <div className="row-text">
        <div className="row-title">{f.title}</div>
        <div className="muted small">{f.detail}</div>
        {f.action && <div className="small finding-todo">{f.action}</div>}
      </div>
    </div>
  );
}

function Pair({ k, v }: { k: string; v: ReactNode }) {
  return (
    <>
      <dt>{k}</dt>
      <dd>{v}</dd>
    </>
  );
}
