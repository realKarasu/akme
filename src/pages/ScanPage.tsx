import { useCallback, useEffect, useRef, useState } from "react";
import type { DefenderResult, FileReport, ScanHistoryEntry, VtReport } from "../types";
import { useStore } from "../store";
import { api, errorText, isTauri } from "../lib/backend";
import { fileSize } from "../lib/format";
import { Icon } from "../components/Icon";
import { Chip, Panel } from "../components/ui";
import { DefenderLine, FileFacts, HistoryList, VtResult, vtTone } from "./ScanParts";
import "./scan.css";

/** VirusTotal takes files up to 650 MB through its upload address. */
const UPLOAD_LIMIT = 650 << 20;

type VtState = { kind: "none" } | { kind: "unknown" } | { kind: "found"; report: VtReport };

function KeyPanel({ saved, onChange }: { saved: boolean; onChange: (saved: boolean) => void }) {
  const { toast } = useStore();
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);

  const save = async () => {
    setBusy(true);
    try {
      await api.scanKeySave(key);
      setKey("");
      onChange(true);
      toast("Your VirusTotal key is saved in Windows Credential Manager.", "good");
    } catch (e) {
      toast(errorText(e), "bad");
    }
    setBusy(false);
  };

  const remove = async () => {
    setBusy(true);
    try {
      await api.scanKeyRemove();
      onChange(false);
      toast("The VirusTotal key is removed from this PC.", "good");
    } catch (e) {
      toast(errorText(e), "bad");
    }
    setBusy(false);
  };

  if (saved)
    return (
      <div className="scan-row">
        <Chip tone="good">A key is saved</Chip>
        <span className="muted small">It stays in Windows Credential Manager. Akmē never shows it again.</span>
        <button type="button" className="btn small ghost" disabled={busy} onClick={remove}>
          <Icon name="trash" size={14} /> Remove key
        </button>
      </div>
    );
  return (
    <div className="scan-key">
      <p className="muted small">
        VirusTotal needs your own key. A free account gives one, good for 4 requests a minute and 500 a day.{" "}
        <button type="button" className="link-btn" onClick={() => api.scanOpen("key").catch(() => {})}>
          Get your key on virustotal.com
        </button>
      </p>
      <form
        className="scan-row"
        onSubmit={(e) => {
          e.preventDefault();
          if (key.trim()) save();
        }}
      >
        <input
          className="input grow"
          type="password"
          autoComplete="off"
          spellCheck={false}
          placeholder="Paste your VirusTotal key"
          aria-label="VirusTotal key"
          value={key}
          onChange={(e) => setKey(e.target.value)}
        />
        <button type="submit" className="btn" disabled={busy || !key.trim()}>
          Save key
        </button>
      </form>
    </div>
  );
}

export function ScanPage() {
  const { toast, scanTarget, setScanTarget } = useStore();
  const [report, setReport] = useState<FileReport | null>(null);
  const [reading, setReading] = useState<string | null>(null);
  const [defender, setDefender] = useState<DefenderResult | null>(null);
  const [defenderBusy, setDefenderBusy] = useState(false);
  const [keySaved, setKeySaved] = useState(false);
  const [vt, setVt] = useState<VtState>({ kind: "none" });
  const [vtBusy, setVtBusy] = useState<"lookup" | "upload" | null>(null);
  const [progress, setProgress] = useState("");
  const [confirming, setConfirming] = useState(false);
  const [history, setHistory] = useState<ScanHistoryEntry[]>([]);
  const [dragging, setDragging] = useState(false);
  // The file on screen, so answers about a file picked before are dropped.
  const current = useRef<string | null>(null);

  const loadHistory = useCallback(() => {
    api.scanHistory().then(setHistory).catch(() => {});
  }, []);

  const scan = useCallback(
    async (path: string) => {
      current.current = path;
      setReading(path);
      setReport(null);
      setDefender(null);
      setVt({ kind: "none" });
      setConfirming(false);
      setProgress("");
      try {
        const r = await api.scanFile(path);
        if (current.current !== path) return;
        setReport(r);
        setReading(null);
        setDefenderBusy(true);
        try {
          const d = await api.scanDefender(path, r.sha256);
          if (current.current === path) setDefender(d);
        } catch (e) {
          if (current.current === path) setDefender({ state: "failed", threats: [], detail: errorText(e) });
        }
        if (current.current === path) setDefenderBusy(false);
        loadHistory();
      } catch (e) {
        if (current.current !== path) return;
        setReading(null);
        toast(errorText(e), "bad");
      }
    },
    [toast, loadHistory],
  );

  useEffect(() => {
    api.scanKeyStatus().then(setKeySaved).catch(() => {});
    loadHistory();
    const off = api.onScanProgress(setProgress);
    return off;
  }, [loadHistory]);

  // A file sent from another page (Processes): scan it, then hand the slot back.
  useEffect(() => {
    if (!scanTarget) return;
    setScanTarget(null);
    scan(scanTarget.path);
  }, [scanTarget, setScanTarget, scan]);

  // Files dropped on the window arrive as paths from Tauri, never as their content.
  useEffect(() => {
    if (!isTauri) return;
    let off: (() => void) | null = null;
    let gone = false;
    import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
      getCurrentWebview()
        .onDragDropEvent((e) => {
          const p = e.payload;
          if (p.type === "enter") setDragging(true);
          else if (p.type === "leave") setDragging(false);
          else if (p.type === "drop") {
            setDragging(false);
            if (p.paths.length > 1) toast("Drop one file at a time. Akmē scans the first one.", "info");
            if (p.paths[0]) scan(p.paths[0]);
          }
        })
        .then((u) => {
          if (gone) u();
          else off = u;
        }),
    );
    return () => {
      gone = true;
      off?.();
    };
  }, [scan, toast]);

  const pick = async () => {
    try {
      const path = await api.scanPick();
      if (path) scan(path);
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  const lookup = async () => {
    if (!report) return;
    const path = report.path;
    setVtBusy("lookup");
    setProgress("");
    try {
      const r = await api.scanVtLookup(report.sha256, report.name);
      if (current.current === path) setVt(r ? { kind: "found", report: r } : { kind: "unknown" });
      loadHistory();
    } catch (e) {
      toast(errorText(e), "bad");
    }
    setVtBusy(null);
    setProgress("");
  };

  const upload = async () => {
    if (!report) return;
    const path = report.path;
    setConfirming(false);
    setVtBusy("upload");
    setProgress("");
    try {
      const r = await api.scanVtUpload(path, report.sha256);
      if (current.current === path) setVt({ kind: "found", report: r });
      loadHistory();
    } catch (e) {
      toast(errorText(e), "bad");
    }
    setVtBusy(null);
    setProgress("");
  };

  const clearHistory = async () => {
    await api.scanHistoryClear().catch(() => {});
    loadHistory();
  };

  const openReport = (sha256: string) => api.scanOpen("report", sha256).catch((e) => toast(errorText(e), "bad"));

  const busy = !!reading || defenderBusy || !!vtBusy;
  const verdict =
    defender?.state === "threat"
      ? { text: "Defender found a threat", tone: "bad" as const }
      : vt.kind === "found" && vtTone(vt.report.stats) !== "good"
        ? { text: `${vt.report.stats.malicious + vt.report.stats.suspicious} engines flag it`, tone: vtTone(vt.report.stats) }
        : null;

  return (
    <div className={`page scan-page ${dragging ? "dragging" : ""}`}>
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Virus scan</h1>
            {verdict && <Chip tone={verdict.tone}>{verdict.text}</Chip>}
          </div>
          <p className="muted">
            Pick or drop a file. Akmē reads it on this PC and asks Microsoft Defender. VirusTotal only gets its hash when you ask, and the file itself only if you send it.
          </p>
        </div>
        <div className="hero-actions">
          <button type="button" className="btn primary" disabled={!!reading || vtBusy === "upload"} onClick={pick}>
            <Icon name="folder" size={15} /> {reading ? "Reading..." : "Pick a file"}
          </button>
        </div>
      </section>

      {!report && (
        <section className={`panel scan-drop ${dragging ? "over" : ""}`}>
          <Icon name="download" size={22} />
          <p>{reading ? `Reading ${reading.split(/[\\/]/).pop()}...` : dragging ? "Drop it here" : "Drop a file anywhere on this window"}</p>
          <p className="muted small">Nothing leaves this PC until you press a VirusTotal button.</p>
        </section>
      )}

      {report && (
        <Panel title={report.name} subtitle={report.path} className="scan-file">
          <h3 className="scan-step">On this PC</h3>
          <FileFacts report={report} />
          <h3 className="scan-step">Microsoft Defender</h3>
          <DefenderLine result={defender} busy={defenderBusy} />
        </Panel>
      )}

      <Panel title="VirusTotal" subtitle="About 70 antivirus engines at once. Akmē sends only the SHA-256 hash unless you choose to upload the file.">
        <KeyPanel saved={keySaved} onChange={setKeySaved} />
        {report && keySaved && (
          <div className="scan-vt-actions">
            {vt.kind === "none" && (
              <button type="button" className="btn" disabled={busy} onClick={lookup}>
                <Icon name="search" size={15} /> {vtBusy === "lookup" ? "Asking..." : "Check the hash on VirusTotal"}
              </button>
            )}
            {vt.kind === "unknown" && !confirming && vtBusy !== "upload" && (
              <div className="scan-row">
                <span>VirusTotal has never seen this file.</span>
                {report.size > UPLOAD_LIMIT ? (
                  <span className="muted small">At {fileSize(report.size)} it is too big to upload (650 MB at most).</span>
                ) : (
                  <button type="button" className="btn" disabled={busy} onClick={() => setConfirming(true)}>
                    Upload the file...
                  </button>
                )}
              </div>
            )}
            {confirming && (
              <div className="note warn scan-confirm">
                <p>
                  Files uploaded to VirusTotal become available to its paying customers and stay there. Do not upload anything private, like documents, or files with your name or
                  passwords in them.
                </p>
                <div className="scan-row">
                  <button type="button" className="btn primary" onClick={upload}>
                    Upload {report.name}
                  </button>
                  <button type="button" className="btn ghost" onClick={() => setConfirming(false)}>
                    Cancel
                  </button>
                </div>
              </div>
            )}
            {vtBusy && (
              <div className="scan-row">
                <span className="muted small">{progress || (vtBusy === "upload" ? "Uploading..." : "Asking VirusTotal...")}</span>
                {vtBusy === "upload" && (
                  <button type="button" className="btn small ghost" onClick={() => api.scanVtCancel()}>
                    Stop waiting
                  </button>
                )}
              </div>
            )}
            {vt.kind === "found" && <VtResult report={vt.report} onOpen={() => openReport(vt.report.sha256)} />}
          </div>
        )}
        {!report && keySaved && <p className="muted small">Scan a file first, then check it here.</p>}
      </Panel>

      <Panel
        title="Last scans"
        right={
          history.length > 0 && (
            <button type="button" className="btn small ghost" onClick={clearHistory}>
              Clear
            </button>
          )
        }
      >
        <HistoryList entries={history} onOpen={openReport} />
      </Panel>
    </div>
  );
}
