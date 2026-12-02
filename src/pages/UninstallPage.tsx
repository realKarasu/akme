import { useCallback, useEffect, useMemo, useState } from "react";
import type { Leftover, Program, ProgramList, UninstallOutcome, UninstallProgress } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { count, fileSize } from "../lib/format";
import { Icon } from "../components/Icon";
import { Chip, Panel, Segmented } from "../components/ui";
import "./uninstall.css";

type Sort = "name" | "size" | "date";

const KIND: Record<Leftover["kind"], string> = { folder: "Folder", registry: "Registry key", shortcut: "Shortcut" };

const day = (d: string | null) =>
  d ? new Date(`${d}T12:00:00`).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" }) : "";

// Kept while Akmē runs, so leaving the page during an uninstall does not lose what it found.
let lastOutcome: UninstallOutcome | null = null;
let running: Promise<UninstallOutcome> | null = null;
let runningName = "";
let lastProgress: UninstallProgress | null = null;

export function UninstallPage() {
  const { toast } = useStore();
  const [list, setList] = useState<ProgramList | null>(null);
  const [loading, setLoading] = useState(true);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<Sort>("name");
  const [target, setTarget] = useState<Program | null>(null);
  const [force, setForce] = useState(false);
  const [quiet, setQuiet] = useState(false);
  const [restorePoint, setRestorePoint] = useState(false);
  const [busy, setBusy] = useState<"run" | "remove" | "admin" | null>(running ? "run" : null);
  const [progress, setProgress] = useState<UninstallProgress | null>(running ? lastProgress : null);
  const [outcome, setOutcome] = useState<UninstallOutcome | null>(lastOutcome);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [errors, setErrors] = useState<string[]>([]);

  const load = useCallback(() => {
    setLoading(true);
    api
      .uninstallList()
      .then(setList)
      .catch((e) => toast(errorText(e), "bad"))
      .finally(() => setLoading(false));
  }, [toast]);

  useEffect(load, [load]);

  useEffect(
    () =>
      api.onUninstallProgress((p) => {
        lastProgress = p;
        setProgress(p);
      }),
    [],
  );

  // An uninstall started before the page was left: pick up its answer.
  useEffect(() => {
    if (!running) return;
    let live = true;
    running
      .then((o) => live && show(o))
      .catch(() => {})
      .finally(() => live && setBusy(null));
    return () => {
      live = false;
    };
  }, []);

  const show = (o: UninstallOutcome) => {
    lastOutcome = o;
    setOutcome(o);
    setPicked(new Set());
    setErrors(o.errors);
  };

  const admin = !!list?.admin;
  const programs = useMemo(() => list?.programs ?? [], [list]);
  const locked = programs.filter((p) => p.needsAdmin).length;

  const q = query.trim().toLowerCase();
  const shown = useMemo(() => {
    const rows = q ? programs.filter((p) => `${p.name} ${p.publisher}`.toLowerCase().includes(q)) : [...programs];
    if (sort === "size") rows.sort((a, b) => b.size - a.size || a.name.localeCompare(b.name));
    else if (sort === "date") rows.sort((a, b) => (b.installDate ?? "").localeCompare(a.installDate ?? "") || a.name.localeCompare(b.name));
    else rows.sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" }));
    return rows;
  }, [programs, q, sort]);

  const choose = (p: Program) => {
    setTarget(p);
    setForce(!p.hasUninstaller);
    setQuiet(false);
    setRestorePoint(false);
  };

  const start = async () => {
    if (!target) return;
    const p = target;
    setBusy("run");
    setTarget(null);
    setOutcome(null);
    lastOutcome = null;
    setErrors([]);
    runningName = p.name;
    lastProgress = null;
    setProgress(null);
    running = api.uninstallRun(p.id, restorePoint && admin, quiet && p.quiet, force);
    try {
      const o = await running;
      show(o);
      if (o.stillInstalled) toast(`${o.name} is still installed.`, "info");
      else if (o.leftovers.length === 0) toast(`${o.name} is gone, and it left nothing behind.`, "good");
      load();
    } catch (e) {
      toast(errorText(e), "bad");
    }
    running = null;
    setBusy(null);
    setProgress(null);
  };

  const remove = async () => {
    if (!outcome) return;
    setBusy("remove");
    try {
      const r = await api.uninstallRemove([...picked]);
      setErrors(r.errors);
      const left = outcome.leftovers.filter((l) => !picked.has(l.id) || r.errors.some((e) => e.startsWith(l.path)));
      show({ ...outcome, leftovers: left, errors: [] });
      setErrors(r.errors);
      const what = `${count(r.removed, "item")} deleted${r.freedBytes ? `, ${fileSize(r.freedBytes)} freed` : ""}.`;
      toast(r.errors.length ? `${what} ${count(r.errors.length, "item")} could not be deleted.` : what, r.errors.length ? "info" : "good");
    } catch (e) {
      toast(errorText(e), "bad");
    }
    setBusy(null);
  };

  const close = () => {
    lastOutcome = null;
    setOutcome(null);
    setErrors([]);
  };

  const restartAdmin = async () => {
    setBusy("admin");
    try {
      await api.restartAdmin("uninstall");
    } catch (e) {
      toast(errorText(e), "bad");
      setBusy(null);
    }
  };

  const can = (l: Leftover) => admin || !l.needsAdmin;
  const choosable = outcome?.leftovers.filter(can) ?? [];
  const pickedBytes = choosable.filter((l) => picked.has(l.id)).reduce((n, l) => n + l.bytes, 0);
  const tick = (id: string, on: boolean) =>
    setPicked((old) => {
      const next = new Set(old);
      if (on) next.add(id);
      else next.delete(id);
      return next;
    });

  return (
    <div className="page uninstall-page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Uninstaller</h1>
            {list && <Chip>{count(programs.length, "program")}</Chip>}
          </div>
          <p className="muted">
            Remove a program with its own uninstaller, then clear what it left behind: folders, registry keys and shortcuts. You see every leftover and choose what goes.
          </p>
        </div>
        <div className="hero-actions">
          <button type="button" className="btn ghost" disabled={loading || !!busy} onClick={load}>
            <Icon name="reset" size={15} /> {loading ? "Reading..." : "Refresh the list"}
          </button>
        </div>
      </section>

      {list && !admin && locked > 0 && (
        <div className="clean-admin panel">
          <div className="row-text">
            <div className="row-title">{count(locked, "program")} need administrator</div>
            <div className="muted small">
              They are installed for every account, in Program Files and the machine part of the registry. Their uninstaller may ask Windows for permission on its own, but
              Akmē can only clear their leftovers as administrator. Windows asks for permission, then Akmē opens again on this page.
            </div>
          </div>
          <button type="button" className="btn" disabled={!!busy} onClick={restartAdmin}>
            Restart as administrator
          </button>
        </div>
      )}

      {list?.storeError && <div className="note warn">Microsoft Store apps are not listed: {list.storeError}</div>}

      {busy === "run" && (
        <div className="clean-admin panel">
          <div className="row-text">
            <div className="row-title">Removing {runningName}</div>
            <div className="muted small">{progress?.label ?? "Starting..."} Finish the uninstaller's own window if it opens one.</div>
          </div>
        </div>
      )}

      {target && !busy && (
        <Panel
          title={`Uninstall ${target.name}?`}
          subtitle={
            force
              ? "Force remove skips the program's uninstaller and looks for its files and settings straight away. Close the program first."
              : "Akmē starts the program's own uninstaller and waits for it to close, then looks for what it left behind."
          }
        >
          <div className="un-confirm">
            {admin && (
              <label className="debloat-check">
                <input type="checkbox" checked={restorePoint} onChange={(e) => setRestorePoint(e.target.checked)} />
                <span className="muted small">Make a restore point first</span>
              </label>
            )}
            {target.quiet && target.source === "program" && !force && (
              <label className="debloat-check">
                <input type="checkbox" checked={quiet} onChange={(e) => setQuiet(e.target.checked)} />
                <span className="muted small">Uninstall silently, without the program's window</span>
              </label>
            )}
            {target.source === "program" && (
              <label className="debloat-check">
                <input type="checkbox" checked={force} disabled={!target.hasUninstaller} onChange={(e) => setForce(e.target.checked)} />
                <span className="muted small">
                  Force remove{target.hasUninstaller ? " (skip the uninstaller)" : ": this program has no uninstaller of its own"}
                </span>
              </label>
            )}
            {target.needsAdmin && <div className="note warn">This program is installed for every account. Akmē can only clear its leftovers as administrator.</div>}
            <div className="un-buttons">
              <button type="button" className="btn primary" onClick={start}>
                <Icon name="trash" size={15} /> {force ? "Force remove" : "Uninstall"}
              </button>
              <button type="button" className="btn ghost" onClick={() => setTarget(null)}>
                Cancel
              </button>
            </div>
          </div>
        </Panel>
      )}

      {outcome && busy !== "run" && (
        <Panel
          title={outcome.stillInstalled ? `${outcome.name} is still installed` : `What ${outcome.name} left behind`}
          subtitle={
            outcome.stillInstalled
              ? "The uninstaller was cancelled or did not finish, so its files are not leftovers. Try again, or use Force remove."
              : outcome.leftovers.length === 0
                ? "Akmē found no folder, registry key or shortcut named after it."
                : "Tick what to delete. Only folders and keys named after the program are listed. Check each path before you delete it."
          }
          right={
            <button type="button" className="btn ghost" disabled={!!busy} onClick={close}>
              <Icon name="close" size={15} /> Close
            </button>
          }
        >
          {outcome.leftovers.length > 0 && (
            <>
              <div className="bind-list">
                {outcome.leftovers.map((l) => (
                  <label key={l.id} className={`bind-row clean-row un-leftover ${can(l) ? "" : "locked"}`}>
                    <input type="checkbox" checked={picked.has(l.id) && can(l)} disabled={!can(l) || !!busy} onChange={(e) => tick(l.id, e.target.checked)} />
                    <div className="row-text">
                      <div className="row-title">
                        {KIND[l.kind]}
                        {l.needsAdmin && !admin && <Chip tone="warn">Administrator</Chip>}
                      </div>
                      <div className="muted small mono un-path">{l.path}</div>
                      <div className="muted small">{l.reason}</div>
                    </div>
                    <span className="mono clean-size">{l.kind === "registry" ? "" : fileSize(l.bytes)}</span>
                  </label>
                ))}
              </div>
              <div className="un-buttons">
                <button type="button" className="btn primary" disabled={!!busy || picked.size === 0} onClick={remove}>
                  <Icon name="trash" size={15} /> {busy === "remove" ? "Deleting..." : picked.size ? `Delete ${count(picked.size, "item")} (${fileSize(pickedBytes)})` : "Delete"}
                </button>
                <button type="button" className="btn ghost" disabled={!!busy || choosable.length === 0} onClick={() => setPicked(new Set(choosable.map((l) => l.id)))}>
                  <Icon name="check" size={15} /> Tick all
                </button>
              </div>
            </>
          )}
        </Panel>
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

      <div className="un-tools">
        <label className="debloat-search grow">
          <Icon name="search" size={15} />
          <input className="input grow" type="search" placeholder="Search by name or publisher" aria-label="Search the programs" value={query} onChange={(e) => setQuery(e.target.value)} />
          <span className="muted small mono">{list ? `${shown.length} of ${programs.length}` : ""}</span>
        </label>
        <Segmented
          small
          value={sort}
          options={[
            { value: "name", label: "Name" },
            { value: "size", label: "Size" },
            { value: "date", label: "Date" },
          ]}
          onChange={(v) => setSort(v as Sort)}
        />
      </div>

      {!list ? (
        <p className="muted small">Reading the installed programs...</p>
      ) : shown.length === 0 ? (
        <p className="muted small">{q ? `No program matches "${query}".` : "No program found."}</p>
      ) : (
        <Panel>
          <div className="bind-list">
            {shown.map((p) => (
              <div key={p.id} className={`bind-row clean-row ${target?.id === p.id ? "un-picked" : ""}`}>
                <div className="row-text">
                  <div className="row-title">
                    {p.name}
                    {p.source === "store" && <Chip tone="accent">Store</Chip>}
                    {p.scope === "user" && p.source === "program" && <Chip>Your account</Chip>}
                    {p.needsAdmin && <Chip tone="warn">Administrator</Chip>}
                    {!p.hasUninstaller && <Chip tone="bad">No uninstaller</Chip>}
                  </div>
                  <div className="muted small">{[p.publisher, p.version && `version ${p.version}`, day(p.installDate)].filter(Boolean).join(", ") || "No details"}</div>
                </div>
                <div className="clean-side">
                  <span className="mono clean-size">{p.size ? fileSize(p.size) : ""}</span>
                  <button type="button" className="btn ghost" disabled={!!busy} onClick={() => choose(p)}>
                    <Icon name="trash" size={15} /> Uninstall
                  </button>
                </div>
              </div>
            ))}
          </div>
        </Panel>
      )}
    </div>
  );
}
