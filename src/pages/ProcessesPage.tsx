import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ProcessGroup, ProcessSnapshot, StartupEntry, Trust, TrustLevel } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { count, fileSize } from "../lib/format";
import { Icon } from "../components/Icon";
import { Chip, Panel } from "../components/ui";
import "./pc.css";

const EVERY_MS = 2000;

type SortKey = "name" | "trust" | "cpu" | "memory" | "disk" | "gpu" | "count" | "user" | "started";

const TRUST: Record<TrustLevel, { label: string; tone: "good" | "warn" | "bad" | "plain"; rank: number }> = {
  suspicious: { label: "Suspicious", tone: "bad", rank: 0 },
  check: { label: "Check", tone: "warn", rank: 1 },
  pending: { label: "Pending", tone: "plain", rank: 2 },
  trusted: { label: "Trusted", tone: "good", rank: 3 },
};

const COLUMNS: { key: SortKey; label: string; num?: boolean; title?: string }[] = [
  { key: "name", label: "Name" },
  { key: "trust", label: "Trust" },
  { key: "cpu", label: "CPU", num: true, title: "Share of the whole processor" },
  { key: "memory", label: "Memory", num: true, title: "Private working set: memory only this program uses" },
  { key: "disk", label: "Disk", num: true, title: "Read and written per second" },
  { key: "gpu", label: "GPU", num: true, title: "Busiest graphics engine" },
  { key: "count", label: "Copies", num: true },
  { key: "user", label: "User" },
  { key: "started", label: "Started" },
];

const value = (g: ProcessGroup, k: SortKey): number | string => {
  switch (k) {
    case "name":
      return g.name.toLowerCase();
    case "trust":
      return TRUST[g.trust.level].rank;
    case "cpu":
      return g.cpu;
    case "memory":
      return g.memory;
    case "disk":
      return g.diskRead + g.diskWrite;
    case "gpu":
      return g.gpu ?? -1;
    case "count":
      return g.pids.length;
    case "user":
      return (g.user ?? "").toLowerCase();
    case "started":
      return g.started ?? 0;
  }
};

const rate = (b: number) => (b < 1024 ? "0" : `${fileSize(b)}/s`);
const pct = (n: number) => (n < 0.1 ? "0" : n.toFixed(1));

function since(ms: number | null): string {
  if (!ms) return "";
  const d = new Date(ms);
  const today = new Date().toDateString() === d.toDateString();
  return today
    ? d.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })
    : d.toLocaleDateString("en-GB", { day: "numeric", month: "short" });
}

export function TrustChip({ trust }: { trust: Trust }) {
  const t = TRUST[trust.level];
  return (
    <span title={trust.reasons.join(" ")}>
      <Chip tone={t.tone}>{t.label}</Chip>
    </span>
  );
}

export function ProcessesPage() {
  const { toast, setScanTarget } = useStore();
  const [snap, setSnap] = useState<ProcessSnapshot | null>(null);
  const [startup, setStartup] = useState<StartupEntry[] | null>(null);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<{ key: SortKey; down: boolean }>({ key: "cpu", down: true });
  const [open, setOpen] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const inFlight = useRef(false);

  const refresh = useCallback(async () => {
    // Nothing to show while the window is hidden or minimized, so nothing is read.
    if (inFlight.current || document.visibilityState === "hidden") return;
    inFlight.current = true;
    try {
      setSnap(await api.processesSnapshot());
    } catch (e) {
      toast(errorText(e), "bad");
    } finally {
      inFlight.current = false;
    }
  }, [toast]);

  useEffect(() => {
    refresh();
    const timer = window.setInterval(refresh, EVERY_MS);
    const onShow = () => document.visibilityState === "visible" && refresh();
    document.addEventListener("visibilitychange", onShow);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", onShow);
    };
  }, [refresh]);

  useEffect(() => {
    api
      .startupList()
      .then(setStartup)
      .catch((e) => {
        setStartup([]);
        toast(errorText(e), "bad");
      });
  }, [toast]);

  const rows = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = (snap?.groups ?? []).filter(
      (g) => !q || g.name.toLowerCase().includes(q) || (g.path ?? "").toLowerCase().includes(q) || g.services.some((s) => s.toLowerCase().includes(q)),
    );
    const dir = sort.down ? -1 : 1;
    return list.sort((a, b) => {
      const x = value(a, sort.key);
      const y = value(b, sort.key);
      if (x < y) return -dir;
      if (x > y) return dir;
      return a.name.localeCompare(b.name);
    });
  }, [snap, query, sort]);

  const sortBy = (key: SortKey) =>
    setSort((s) => (s.key === key ? { key, down: !s.down } : { key, down: key !== "name" && key !== "user" && key !== "trust" }));

  const end = async (g: ProcessGroup) => {
    setBusy(true);
    try {
      const n = await api.processEnd(g.key, g.pids);
      toast(n > 0 ? `Ended ${count(n, "copy", "copies")} of ${g.name}.` : `${g.name} was already closed.`, "good");
      setConfirm(null);
      setOpen(null);
    } catch (e) {
      toast(errorText(e), "bad");
    } finally {
      setBusy(false);
      refresh();
    }
  };

  const reveal = async (path: string) => {
    try {
      await api.processReveal(path);
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  const restartAdmin = async () => {
    try {
      await api.restartAdmin("processes");
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  const columns = COLUMNS.filter((c) => c.key !== "gpu" || snap?.gpuAvailable);
  const flagged = (snap?.groups ?? []).filter((g) => g.trust.level === "suspicious").length;

  return (
    <div className="page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Processes</h1>
            {flagged > 0 && <Chip tone="bad">{count(flagged, "suspicious program")}</Chip>}
          </div>
          <p className="muted">Every running program, copies added up. Trust comes from the file's signature and where it sits on disk.</p>
          {snap && (
            <div className="pc-stats">
              <Chip>CPU {snap.cpuTotal.toFixed(0)}%</Chip>
              <Chip>
                Memory {fileSize(snap.memoryUsed)} of {fileSize(snap.memoryTotal)}
              </Chip>
              <Chip>{count(snap.groups.length, "program")}</Chip>
            </div>
          )}
        </div>
        <div className="hero-actions">
          <input className="input pc-search" type="search" placeholder="Search name, path or service" aria-label="Search processes" value={query} onChange={(e) => setQuery(e.target.value)} />
        </div>
      </section>

      {snap && !snap.admin && (
        <div className="pc-admin panel">
          <div className="row-text">
            <div className="row-title">Some programs are only partly visible</div>
            <div className="muted small">Windows hides the path, user and disk use of programs that run as administrator or as a service. Akmē can read them as administrator.</div>
          </div>
          <button type="button" className="btn" onClick={restartAdmin}>
            Restart as administrator
          </button>
        </div>
      )}

      <Panel title="Running now" subtitle="Click a program for details and actions. Refreshed every 2 seconds.">
        {!snap ? (
          <p className="muted small">Reading the process list...</p>
        ) : (
          <div className="proc-wrap">
            <table className="proc-table">
              <thead>
                <tr>
                  {columns.map((c) => (
                    <th key={c.key} className={`${c.num ? "num" : ""} ${sort.key === c.key ? "sorted" : ""}`} aria-sort={sort.key === c.key ? (sort.down ? "descending" : "ascending") : "none"}>
                      <button type="button" title={c.title} onClick={() => sortBy(c.key)}>
                        {c.label}
                        {sort.key === c.key && (sort.down ? " ↓" : " ↑")}
                      </button>
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {rows.map((g) => (
                  <Fragment key={g.key}>
                    <tr
                      className={`proc-row ${open === g.key ? "open" : ""}`}
                      tabIndex={0}
                      aria-expanded={open === g.key}
                      onClick={() => setOpen((o) => (o === g.key ? null : g.key))}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          setOpen((o) => (o === g.key ? null : g.key));
                        }
                      }}
                    >
                      <td>
                        <span className="proc-name" title={g.path ?? g.name}>
                          {g.name}
                          {g.critical && <Chip tone="accent">Windows</Chip>}
                        </span>
                      </td>
                      <td>
                        <TrustChip trust={g.trust} />
                      </td>
                      <td className={`num ${g.cpu >= 25 ? "proc-hot" : ""}`}>{pct(g.cpu)}%</td>
                      <td className="num">{fileSize(g.memory)}</td>
                      <td className="num">{rate(g.diskRead + g.diskWrite)}</td>
                      {snap.gpuAvailable && <td className="num">{g.gpu === null ? "" : `${pct(g.gpu)}%`}</td>}
                      <td className="num proc-count">{g.pids.length}</td>
                      <td className="muted">{g.user ?? ""}</td>
                      <td className="muted">{since(g.started)}</td>
                    </tr>
                    {open === g.key && (
                      <tr className="proc-detail">
                        <td colSpan={columns.length}>
                          <Detail
                            g={g}
                            busy={busy}
                            confirming={confirm === g.key}
                            onConfirm={(on) => setConfirm(on ? g.key : null)}
                            onEnd={() => end(g)}
                            onReveal={reveal}
                            onScan={(p) => setScanTarget(p)}
                          />
                        </td>
                      </tr>
                    )}
                  </Fragment>
                ))}
              </tbody>
            </table>
            {rows.length === 0 && <p className="muted small">Nothing matches "{query}".</p>}
          </div>
        )}
      </Panel>

      <Panel title="Starts with Windows" subtitle="What Windows opens when you sign in. Read only: turn entries on or off in Task Manager.">
        {!startup ? (
          <p className="muted small">Reading the startup lists...</p>
        ) : startup.length === 0 ? (
          <p className="muted small">Nothing starts with Windows.</p>
        ) : (
          <div className="bind-list">
            {startup.map((s, i) => (
              <div className="bind-row startup-row" key={`${s.source}-${s.name}-${i}`}>
                <div className="row-text">
                  <div className="row-title">
                    {s.name}
                    {!s.enabled && <Chip>Off</Chip>}
                  </div>
                  <div className="muted small">
                    {s.source}
                    {s.trust.signer ? `, signed by ${s.trust.signer}` : ""}
                  </div>
                  <div className="muted small mono startup-cmd" title={s.command}>
                    {s.command}
                  </div>
                </div>
                <div className="startup-side">
                  <TrustChip trust={s.trust} />
                  {s.path && (
                    <button type="button" className="btn ghost small" title="Open file location" aria-label={`Open the folder of ${s.name}`} onClick={() => reveal(s.path!)}>
                      <Icon name="folder" size={14} />
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}
      </Panel>
    </div>
  );
}

function Detail({
  g,
  busy,
  confirming,
  onConfirm,
  onEnd,
  onReveal,
  onScan,
}: {
  g: ProcessGroup;
  busy: boolean;
  confirming: boolean;
  onConfirm: (on: boolean) => void;
  onEnd: () => void;
  onReveal: (path: string) => void;
  onScan: (path: string) => void;
}) {
  const copies = g.pids.length;
  return (
    <>
      <div className="proc-info small">
        <span className="muted">File</span>
        <span className="mono">{g.path ?? "Windows does not give the path."}</span>
        <span className="muted">Trust</span>
        <div>
          {g.trust.signer ? `Signed by ${g.trust.signer}.` : "No signer."}
          {g.trust.reasons.length > 0 && (
            <ul className="trust-reasons muted">
              {g.trust.reasons.map((r) => (
                <li key={r}>{r}</li>
              ))}
            </ul>
          )}
        </div>
        <span className="muted">Disk</span>
        <span>
          Reads {rate(g.diskRead)}, writes {rate(g.diskWrite)}
        </span>
        <span className="muted">Process IDs</span>
        <span className="mono">{g.pids.join(", ")}</span>
        {g.services.length > 0 && (
          <>
            <span className="muted">Services</span>
            <span>{g.services.join(", ")}</span>
          </>
        )}
        {g.autostart && (
          <>
            <span className="muted">Startup</span>
            <span>Starts with Windows.</span>
          </>
        )}
      </div>
      <div className="proc-actions">
        {g.path && (
          <>
            <button type="button" className="btn small" onClick={() => onReveal(g.path!)}>
              <Icon name="folder" size={14} /> Open file location
            </button>
            <button type="button" className="btn small" onClick={() => onScan(g.path!)}>
              <Icon name="search" size={14} /> Scan this file
            </button>
          </>
        )}
        {g.critical ? (
          <span className="muted small">Part of Windows: ending it would stop the PC, so Akmē does not.</span>
        ) : confirming ? (
          <>
            <span className="small">
              End {copies === 1 ? g.name : `all ${copies} copies of ${g.name}`}? Unsaved work in it is lost.
            </span>
            <button type="button" className="btn small danger" disabled={busy} onClick={onEnd}>
              {busy ? "Ending..." : "End"}
            </button>
            <button type="button" className="btn small ghost" disabled={busy} onClick={() => onConfirm(false)}>
              Cancel
            </button>
          </>
        ) : (
          <button type="button" className="btn small ghost" onClick={() => onConfirm(true)}>
            <Icon name="close" size={14} /> End process
          </button>
        )}
      </div>
    </>
  );
}
