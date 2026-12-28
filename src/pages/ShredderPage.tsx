import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ShredMethod, ShredPlan, ShredProgress, ShredResult } from "../types";
import { useStore } from "../store";
import { api, errorText, isTauri } from "../lib/backend";
import { count, fileSize } from "../lib/format";
import { Icon } from "../components/Icon";
import { Chip, Panel, Row, Segmented } from "../components/ui";
import "./shredder.css";

const METHOD_NOTES: Record<ShredMethod, string> = {
  quick: "1 pass of zeros (0x00).",
  standard: "3 passes (0x00, 0xFF and cryptographic random bytes).",
  thorough: "7 passes of alternating and cryptographic random patterns.",
};

export function ShredderPage() {
  const { toast } = useStore();
  const [paths, setPaths] = useState<string[]>([]);
  const [plan, setPlan] = useState<ShredPlan | null>(null);
  const [method, setMethod] = useState<ShredMethod>("standard");
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState<"inspect" | "shred" | null>(null);
  const [progress, setProgress] = useState<ShredProgress | null>(null);
  const [result, setResult] = useState<ShredResult | null>(null);
  const [dragging, setDragging] = useState(false);
  const pathsRef = useRef<string[]>([]);
  pathsRef.current = paths;

  const refreshPlan = useCallback(
    async (nextPaths: string[]) => {
      const unique = [...new Set(nextPaths.map((p) => p.trim()).filter(Boolean))];
      setPaths(unique);
      setConfirming(false);
      if (unique.length === 0) {
        setPlan(null);
        return;
      }
      setBusy("inspect");
      try {
        const p = await api.shredInspect(unique);
        setPlan(p);
        setPaths(p.targets.map((t) => t.path));
        if (p.rejected.length > 0) {
          toast(p.rejected[0], "bad");
        }
      } catch (e) {
        toast(errorText(e), "bad");
      } finally {
        setBusy(null);
      }
    },
    [toast],
  );

  const addPaths = useCallback(
    (incoming: string[]) => {
      if (incoming.length === 0) return;
      setResult(null);
      refreshPlan([...pathsRef.current, ...incoming]);
    },
    [refreshPlan],
  );

  useEffect(() => api.onShredProgress(setProgress), []);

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
            if (p.paths.length > 0) addPaths(p.paths);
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
  }, [addPaths]);

  const pickFiles = async () => {
    try {
      const chosen = await api.shredPickFiles();
      if (chosen.length > 0) addPaths(chosen);
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  const pickFolder = async () => {
    try {
      const folder = await api.shredPickFolder();
      if (folder) addPaths([folder]);
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  const removeTarget = (path: string) => {
    const left = paths.filter((p) => p !== path);
    refreshPlan(left);
  };

  const clearQueue = () => {
    setPaths([]);
    setPlan(null);
    setConfirming(false);
  };

  const executeShred = async () => {
    if (!plan || plan.targets.length === 0) return;
    setConfirming(false);
    setBusy("shred");
    setProgress(null);
    setResult(null);
    try {
      const res = await api.shredRun({
        paths: plan.targets.map((t) => t.path),
        method,
      });
      setResult(res);
      setPaths([]);
      setPlan(null);
      const msg = `${count(res.filesShredded, "file")} shredded.`;
      toast(res.errors.length ? `${msg} ${count(res.errors.length, "item")} had errors.` : msg, res.errors.length ? "info" : "good");
    } catch (e) {
      toast(errorText(e), "bad");
    } finally {
      setBusy(null);
      setProgress(null);
    }
  };

  const targets = plan?.targets ?? [];
  const totalFiles = useMemo(() => targets.reduce((n, t) => n + t.files, 0), [targets]);
  const totalBytes = useMemo(() => targets.reduce((n, t) => n + t.bytes, 0), [targets]);
  const totalStreams = useMemo(() => targets.reduce((n, t) => n + t.streams, 0), [targets]);
  return (
    <div className={`page shred-page ${dragging ? "dragging" : ""}`}>
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>File Shredder</h1>
            {targets.length > 0 && <Chip tone="bad">{count(totalFiles, "file")} · {fileSize(totalBytes)}</Chip>}
          </div>
          <p className="muted">
            Drop files or folders here to overwrite and permanently delete them. SSDs may retain data. Backups and Windows history are unaffected.
          </p>
        </div>
        <div className="hero-actions shred-actions">
          <button type="button" className="btn primary" disabled={!!busy} onClick={pickFiles}>
            <Icon name="plus" size={15} /> Add files
          </button>
          <button type="button" className="btn ghost" disabled={!!busy} onClick={pickFolder}>
            <Icon name="folder" size={15} /> Add folder
          </button>
          {targets.length > 0 && (
            <button type="button" className="btn ghost" disabled={!!busy} onClick={clearQueue}>
              Clear
            </button>
          )}
        </div>
      </section>

      <section className={`panel scan-drop shred-drop ${targets.length > 0 ? "compact" : ""} ${dragging ? "over" : ""}`}>
        <Icon name="shred" size={22} />
        <p>
          {busy === "inspect"
            ? "Inspecting files..."
            : dragging
              ? "Drop files or folders to queue them for destruction"
              : targets.length > 0
                ? "Drop more files or folders anywhere on this window to add them"
                : "Drop files or folders anywhere on this window"}
        </p>
        <p className="muted small">Nothing is touched until you confirm Destruction below.</p>
      </section>

      {plan && plan.rejected.length > 0 && (
        <div className="note warn">
          <div>Skipped protected or missing items:</div>
          <ul className="debloat-errors">
            {plan.rejected.map((r) => (
              <li key={r}>{r}</li>
            ))}
          </ul>
        </div>
      )}

      {busy === "shred" && (
        <Panel title="Shredding in progress" subtitle="Do not close Akmē until every overwrite pass has finished.">
          <div className="shred-progress">
            <div className="row-title">{progress?.label ?? "Starting overwrite passes..."}</div>
            {progress && progress.totalFiles > 0 && (
              <div className="shred-bar">
                <span
                  style={{
                    width: `${Math.min(100, Math.round(((progress.doneFiles + progress.pass / Math.max(1, progress.totalPasses)) / Math.max(1, progress.totalFiles)) * 100))}%`,
                  }}
                />
              </div>
            )}
          </div>
        </Panel>
      )}

      {result && busy !== "shred" && (
        <Panel
          title={result.errors.length ? "Finished with errors" : "Destruction complete"}
          subtitle="Successfully shredded files were overwritten and deleted without going through the Recycle Bin."
          right={
            <button type="button" className="btn small ghost" onClick={() => setResult(null)}>
              <Icon name="close" size={14} /> Dismiss
            </button>
          }
        >
          <div className="shred-summary">
            <Chip tone="good">{count(result.filesShredded, "file")} shredded ({fileSize(result.bytesWiped)})</Chip>
            {result.foldersRemoved > 0 && <Chip tone="good">{count(result.foldersRemoved, "folder")} removed</Chip>}
            {result.streamsWiped > 0 && <Chip tone="good">{count(result.streamsWiped, "hidden stream")} wiped</Chip>}
          </div>
          {result.errors.length > 0 && (
            <div className="note warn shred-errors">
              <div>Could not be wiped (check if another program still holds them open):</div>
              <ul className="debloat-errors">
                {result.errors.map((e) => (
                  <li key={e}>{e}</li>
                ))}
              </ul>
            </div>
          )}
        </Panel>
      )}

      {targets.length > 0 && busy !== "shred" && (
        <>
          <Panel
            title="Queued for shredding"
            subtitle={
              totalStreams > 0
                ? `${count(totalFiles, "file")} (${fileSize(totalBytes)}) plus ${count(totalStreams, "hidden NTFS stream")} such as download Zone.Identifier.`
                : `${count(totalFiles, "file")} (${fileSize(totalBytes)}) ready to overwrite.`
            }
          >
            <div className="bind-list">
              {targets.map((t) => (
                <div key={t.path} className="bind-row clean-row">
                  <div className="row-text">
                    <div className="row-title">
                      <Icon name={t.isDir ? "folder" : "shred"} size={15} />
                      {t.name}
                      {t.isDir && <Chip>{count(t.files, "file")}</Chip>}
                      {t.streams > 0 && <Chip tone="warn">{count(t.streams, "hidden stream")}</Chip>}
                    </div>
                    <div className="muted small mono un-path">{t.path}</div>
                  </div>
                  <div className="clean-side">
                    <span className="mono clean-size">{fileSize(t.bytes)}</span>
                    <button type="button" className="icon-btn" aria-label={`Remove ${t.name} from queue`} title="Remove from list" onClick={() => removeTarget(t.path)}>
                      <Icon name="close" size={15} />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </Panel>

          <Panel title="Overwrite options" subtitle={METHOD_NOTES[method]}>
            <Row title="Overwrite passes" desc="More passes take longer on large files; Standard overwrites with zeros, ones and random bytes.">
              <Segmented<ShredMethod>
                small
                value={method}
                options={[
                  { value: "quick", label: "Quick (1x)" },
                  { value: "standard", label: "Standard (3x)" },
                  { value: "thorough", label: "Thorough (7x)" },
                ]}
                onChange={setMethod}
              />
            </Row>
          </Panel>

          {!confirming ? (
            <div className="panel shred-footer">
              <div className="row-text">
                <div className="row-title">Ready to destroy {count(totalFiles, "file")}</div>
                <div className="muted small">Bypasses the Recycle Bin. Check every path before confirming.</div>
              </div>
              <button type="button" className="btn primary shred-danger-btn" disabled={!!busy} onClick={() => setConfirming(true)}>
                <Icon name="shred" size={15} /> Shred permanently...
              </button>
            </div>
          ) : (
            <div className="panel shred-confirm">
              <div className="row-title">Destroy {count(totalFiles, "file")} ({fileSize(totalBytes)}) for good?</div>
              <p className="muted small">
                This cannot be undone. Close any program still using these files first.
              </p>
              <div className="un-buttons">
                <button type="button" className="btn primary shred-danger-btn" disabled={!!busy} onClick={executeShred}>
                  <Icon name="shred" size={15} /> Yes, shred {count(totalFiles, "file")}
                </button>
                <button type="button" className="btn ghost" disabled={!!busy} onClick={() => setConfirming(false)}>
                  Cancel
                </button>
              </div>
            </div>
          )}
        </>
      )}
    </div>
  );
}
