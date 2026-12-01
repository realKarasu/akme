import { useCallback, useEffect, useMemo, useState } from "react";
import type { DiscordConversation, DiscordJob, DiscordPace } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { Icon } from "../components/Icon";
import { Panel, Segmented } from "../components/ui";
import { Avatar, Confirm, JobProgress, PacePicker, SignInFirst, jobActive, useDiscordJob, useDiscordProfile } from "../components/Discord";

type Where = "list" | "id";

const SECONDS_EACH: Record<DiscordPace, number> = { careful: 1.9, normal: 1.25 };

/** A yyyy-mm-dd field as milliseconds at local midnight, a day later when `end` is set. */
function dayMs(value: string, end: boolean): number | null {
  if (!value) return null;
  const [y, m, d] = value.split("-").map(Number);
  if (!y || !m || !d) return null;
  return new Date(y, m - 1, d + (end ? 1 : 0)).getTime();
}

function duration(n: number, pace: DiscordPace) {
  const m = Math.round((n * SECONDS_EACH[pace]) / 60);
  if (m < 1) return "under a minute";
  if (m < 60) return `about ${m} min`;
  return `about ${Math.floor(m / 60)} h ${m % 60} min`;
}

function Counts({ job }: { job: DiscordJob }) {
  if (job.kind === "scan") {
    return (
      <div className="dc-counts small">
        <span>
          <b>{job.seen}</b> messages read
        </span>
        <span>
          <b>{job.found}</b> of yours found
        </span>
        <span>
          <b>{job.skipped}</b> system messages left alone
        </span>
      </div>
    );
  }
  return (
    <div className="dc-counts small">
      <span>
        <b>{job.done}</b> deleted
      </span>
      <span>
        <b>{job.failed}</b> failed
      </span>
      <span>
        <b>{job.skipped}</b> skipped
      </span>
      <span>
        <b>{Math.max(0, job.total - job.done - job.failed - job.skipped)}</b> left
      </span>
    </div>
  );
}

export function MessagesPage() {
  const { toast } = useStore();
  const { profile: me, loading, error } = useDiscordProfile();
  const job = useDiscordJob("messages");
  const [chats, setChats] = useState<DiscordConversation[]>([]);
  const [fetching, setFetching] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [where, setWhere] = useState<Where>("list");
  const [query, setQuery] = useState("");
  const [picked, setPicked] = useState<string | null>(null);
  const [typed, setTyped] = useState("");
  const [from, setFrom] = useState("");
  const [until, setUntil] = useState("");
  const [pace, setPace] = useState<DiscordPace>("careful");
  const [asking, setAsking] = useState(false);
  const busy = jobActive(job);

  const load = useCallback(async () => {
    setFetching(true);
    try {
      setChats(await api.discordConversations());
    } catch (e) {
      toast(errorText(e), "bad");
    } finally {
      setFetching(false);
      setLoaded(true);
    }
  }, [toast]);

  useEffect(() => {
    if (me) load();
  }, [me, load]);

  // Coming back to the page shows the conversation the job is about.
  useEffect(() => {
    if (!loaded || !job?.channel || picked !== null || typed) return;
    if (chats.some((c) => c.id === job.channel)) setPicked(job.channel);
    else {
      setWhere("id");
      setTyped(job.channel);
    }
  }, [job?.channel, chats, loaded, picked, typed]);

  const channel = (where === "list" ? picked : typed.trim()) || null;
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return chats.filter((c) => !q || c.name.toLowerCase().includes(q));
  }, [chats, query]);
  const after = dayMs(from, false);
  const before = dayMs(until, true);
  const badDates = after !== null && before !== null && after >= before;
  const counted = job && job.kind === "scan" && job.state === "done" && job.channel === channel ? job.found : null;

  const count = async () => {
    if (!channel) return;
    try {
      await api.discordScanStart(channel, after, before);
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  const remove = async () => {
    setAsking(false);
    if (!channel) return;
    try {
      await api.discordDeleteStart(channel, pace);
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  return (
    <div className="page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Messages</h1>
          </div>
          <p className="muted">
            Delete every message you sent in a conversation or a server channel. Akmē first counts them, then deletes them one by one. Deleted
            messages cannot be brought back.
          </p>
        </div>
        {me && (
          <div className="hero-actions">
            <button type="button" className="btn ghost" disabled={fetching} onClick={load}>
              <Icon name="reset" size={16} /> {fetching ? "Reading" : "Refresh"}
            </button>
          </div>
        )}
      </section>

      {!me && <SignInFirst loading={loading} error={error} />}

      {job && (
        <Panel title={job.kind === "scan" ? "Counting your messages" : "Deleting your messages"} subtitle={job.label}>
          <JobProgress job={job}>
            <Counts job={job} />
          </JobProgress>
        </Panel>
      )}

      {me && (
        <div className="dc-grid">
          <Panel title="Where" subtitle="A private conversation, a group, or a server channel by its id.">
            <div className="dc-toolbar">
              <Segmented
                value={where}
                options={[
                  { value: "list", label: "Conversations" },
                  { value: "id", label: "Channel id" },
                ]}
                onChange={(v: Where) => setWhere(v)}
              />
            </div>
            {where === "list" ? (
              <>
                <div className="dc-toolbar">
                  <input
                    className="input grow"
                    type="search"
                    placeholder="Search by name"
                    aria-label="Search conversations"
                    value={query}
                    onChange={(e) => setQuery(e.target.value)}
                  />
                </div>
                <div className="dc-list" role="radiogroup" aria-label="Conversations">
                  {shown.map((c) => (
                    <label key={c.id} className={`dc-item ${picked === c.id ? "on" : ""}`}>
                      <input type="radio" name="dc-chat" checked={picked === c.id} disabled={busy} onChange={() => setPicked(c.id)} />
                      <Avatar url={c.avatarUrl} name={c.name} size={32} />
                      <span className="dc-item-text">
                        <span className="dc-item-name">{c.name}</span>
                        <span className="muted small">{c.kind === "group" ? "Group" : "Private"}</span>
                      </span>
                    </label>
                  ))}
                  {!shown.length && <p className="muted dc-empty">{fetching ? "Reading your conversations." : "No conversation here."}</p>}
                </div>
              </>
            ) : (
              <div className="dc-form">
                <input
                  className="input"
                  inputMode="numeric"
                  placeholder="Channel id, like 123456789012345678"
                  aria-label="Channel id"
                  disabled={busy}
                  value={typed}
                  onChange={(e) => setTyped(e.target.value.replace(/[^\d]/g, ""))}
                />
                <p className="muted small">
                  In Discord, open Settings, Advanced, and turn on Developer Mode. Then right-click the channel and pick Copy Channel ID.
                </p>
              </div>
            )}
          </Panel>

          <Panel title="What" subtitle="Only your own messages. System messages, like calls and pins, stay.">
            <div className="dc-form">
              <div className="dc-line">
                <label className="field" style={{ flex: 1 }}>
                  <span className="row-title">From</span>
                  <input className="input" type="date" value={from} disabled={busy} onChange={(e) => setFrom(e.target.value)} />
                </label>
                <label className="field" style={{ flex: 1 }}>
                  <span className="row-title">Until</span>
                  <input className="input" type="date" value={until} disabled={busy} onChange={(e) => setUntil(e.target.value)} />
                </label>
              </div>
              <p className="muted small">{badDates ? "The start date must come before the end date." : "Leave both empty for all time."}</p>
              <div className="dc-line">
                <span className="muted small">Pace</span>
                <PacePicker value={pace} onChange={setPace} />
              </div>
              <div className="hero-actions">
                <button type="button" className="btn ghost" disabled={!channel || busy || badDates} onClick={count}>
                  <Icon name="search" size={16} /> Count my messages
                </button>
                <button type="button" className="btn danger" disabled={!counted || busy} onClick={() => setAsking(true)}>
                  <Icon name="trash" size={16} /> {counted ? `Delete ${counted}` : "Delete"}
                </button>
              </div>
              {counted === 0 && <p className="muted small">None of your messages were found here.</p>}
              {!counted && channel && !busy && <p className="muted small">Count first: Akmē shows how many it will delete before it starts.</p>}
            </div>
          </Panel>
        </div>
      )}

      {asking && counted && (
        <Confirm title={`Delete ${counted} ${counted === 1 ? "message" : "messages"}?`} yes="Delete" danger onYes={remove} onNo={() => setAsking(false)}>
          <p className="muted">
            The messages Akmē counted in {job?.label || "this conversation"} go away for everyone. This cannot be undone.
          </p>
          <p className="muted">
            At this pace it takes {duration(counted, pace)}. You can pause or stop at any time, and it keeps going if you leave this page.
          </p>
        </Confirm>
      )}
    </div>
  );
}
