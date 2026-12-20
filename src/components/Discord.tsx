// Pieces shared by the Account, Friends and Messages pages.
import { useEffect, useRef, useState, type ReactNode } from "react";
import type { DiscordJob, DiscordPace, DiscordProfile } from "../types";
import { api, errorText } from "../lib/backend";
import { Segmented } from "./ui";
import "./discord.css";

export const PACES: { value: DiscordPace; label: string }[] = [
  { value: "careful", label: "Careful" },
  { value: "normal", label: "Normal" },
];

/** The signed-in account, read once when the page opens. */
export function useDiscordProfile() {
  const [profile, setProfile] = useState<DiscordProfile | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    api
      .discordProfile()
      .then((p) => live && setProfile(p))
      .catch((e) => live && setError(errorText(e)))
      .finally(() => live && setLoading(false));
    return () => {
      live = false;
    };
  }, []);
  return { profile, setProfile, loading, error };
}

/** The friends or messages job, picked up again when the page opens and kept in step. */
export function useDiscordJob(slot: DiscordJob["slot"]) {
  const [job, setJob] = useState<DiscordJob | null>(null);
  useEffect(() => {
    let live = true;
    api.discordJobs().then((all) => {
      if (live) setJob((cur) => cur ?? all.find((j) => j.slot === slot) ?? null);
    });
    const off = api.onDiscordJob((j) => {
      if (j.slot === slot) setJob(j);
    });
    return () => {
      live = false;
      off();
    };
  }, [slot]);
  return job;
}

export const jobActive = (j: DiscordJob | null) => !!j && (j.state === "running" || j.state === "paused");

export function Avatar({ url, name, size = 40 }: { url: string | null; name: string; size?: number }) {
  const [broken, setBroken] = useState(false);
  const letter = (name.trim()[0] ?? "?").toUpperCase();
  return (
    <span className="dc-avatar" style={{ width: size, height: size, fontSize: size * 0.42 }} aria-hidden="true">
      {url && !broken ? <img src={url} alt="" referrerPolicy="no-referrer" onError={() => setBroken(true)} /> : letter}
    </span>
  );
}

/** A question in front of the page. Escape or a click outside cancels. */
export function Confirm({
  title,
  children,
  yes,
  danger = false,
  onYes,
  onNo,
}: {
  title: string;
  children: ReactNode;
  yes: string;
  danger?: boolean;
  onYes: () => void;
  onNo: () => void;
}) {
  const cancel = useRef<HTMLButtonElement>(null);
  const no = useRef(onNo);
  no.current = onNo;
  useEffect(() => {
    cancel.current?.focus();
    const key = (e: KeyboardEvent) => e.key === "Escape" && no.current();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);
  return (
    <div className="dc-scrim" onMouseDown={(e) => e.target === e.currentTarget && onNo()}>
      <div className="dc-dialog panel" role="alertdialog" aria-modal="true" aria-label={title}>
        <h2>{title}</h2>
        <div className="dc-dialog-body">{children}</div>
        <div className="hero-actions dc-dialog-actions">
          <button ref={cancel} type="button" className="btn ghost" onClick={onNo}>
            Cancel
          </button>
          <button type="button" className={`btn ${danger ? "danger" : "primary"}`} onClick={onYes}>
            {yes}
          </button>
        </div>
      </div>
    </div>
  );
}

export function PacePicker({ value, onChange }: { value: DiscordPace; onChange: (p: DiscordPace) => void }) {
  return <Segmented small value={value} options={PACES} onChange={onChange} />;
}

export function formatEta(secs: number | null): string {
  if (secs === null) return "";
  if (secs < 60) return "less than a minute left";
  const m = Math.round(secs / 60);
  if (m < 60) return `about ${m} min left`;
  const h = Math.floor(m / 60);
  return `about ${h} h ${m % 60} min left`;
}

const STATE_TEXT: Record<DiscordJob["state"], string> = {
  running: "Running",
  paused: "Paused",
  done: "Done",
  stopped: "Stopped",
  failed: "Stopped on an error",
};

/** The progress of a job, with pause, resume and stop. */
export function JobProgress({ job, children }: { job: DiscordJob; children?: ReactNode }) {
  const active = jobActive(job);
  const counting = job.kind === "scan";
  const share = counting ? null : job.total ? Math.min(1, (job.done + job.failed + job.skipped) / job.total) : 1;
  const control = (a: "pause" | "resume" | "stop") => api.discordJobControl(job.slot, a).catch(() => undefined);
  return (
    <div className="clean-meter dc-progress" aria-live="polite">
      <div className="dc-progress-head">
        <strong>{STATE_TEXT[job.state]}</strong>
        <span className="muted small">{active && !counting ? formatEta(job.etaSecs) : ""}</span>
      </div>
      <div className="clean-bar">
        <div className={`clean-fill ${counting && active ? "scanning" : ""}`} style={{ width: `${share === null ? 100 : share * 100}%` }} />
      </div>
      {children}
      {job.slowed && active && <p className="muted small">Discord asked to slow down, so Akmē now waits longer between steps.</p>}
      {job.error && <p className="dc-error small">{job.error}</p>}
      {active && (
        <div className="hero-actions">
          {job.state === "running" ? (
            <button type="button" className="btn ghost small" onClick={() => control("pause")}>
              Pause
            </button>
          ) : (
            <button type="button" className="btn ghost small" onClick={() => control("resume")}>
              Resume
            </button>
          )}
          <button type="button" className="btn ghost small" onClick={() => control("stop")}>
            Stop
          </button>
        </div>
      )}
    </div>
  );
}

/** What the Friends and Messages pages show before a token is kept. */
export function SignInFirst({ loading, error }: { loading: boolean; error: string | null }) {
  if (loading) return <p className="muted">Checking your Discord account.</p>;
  if (error) return <p className="dc-error">{error}</p>;
  return <p className="muted">Sign in under Discord &gt; Account first.</p>;
}
