import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { DiscordPace, DiscordRelation, RelationKind, RelationTask } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { Icon } from "../components/Icon";
import { Chip, Panel, Segmented } from "../components/ui";
import { Avatar, Confirm, JobProgress, PacePicker, SignInFirst, jobActive, useDiscordJob, useDiscordProfile } from "../components/Discord";

const TABS: { value: RelationKind; label: string }[] = [
  { value: "friend", label: "Friends" },
  { value: "incoming", label: "Received" },
  { value: "outgoing", label: "Sent" },
  { value: "blocked", label: "Blocked" },
];

type Act = { action: RelationTask["action"]; button: string; title: (n: number) => string; text: string; danger: boolean };

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

const ACTS: Record<RelationKind, Act[]> = {
  friend: [
    {
      action: "remove",
      button: "Remove",
      title: (n) => `Remove ${plural(n, "friend", "friends")}?`,
      text: "They are not told, but they will no longer be in your friends list. To be friends again, one of you has to send a new request.",
      danger: true,
    },
  ],
  incoming: [
    { action: "accept", button: "Accept", title: (n) => `Accept ${plural(n, "request", "requests")}?`, text: "They become your friends.", danger: false },
    {
      action: "remove",
      button: "Decline",
      title: (n) => `Decline ${plural(n, "request", "requests")}?`,
      text: "The requests go away. They are not told.",
      danger: true,
    },
  ],
  outgoing: [
    {
      action: "remove",
      button: "Cancel request",
      title: (n) => `Cancel ${plural(n, "request", "requests")}?`,
      text: "The requests you sent are taken back.",
      danger: true,
    },
  ],
  blocked: [
    {
      action: "remove",
      button: "Unblock",
      title: (n) => `Unblock ${plural(n, "person", "people")}?`,
      text: "They can send you messages and friend requests again.",
      danger: false,
    },
  ],
};

const SECONDS_EACH: Record<DiscordPace, number> = { careful: 3.75, normal: 2 };

function minutes(n: number, pace: DiscordPace) {
  const s = Math.round(n * SECONDS_EACH[pace]);
  return s < 60 ? "under a minute" : `about ${Math.round(s / 60)} min`;
}

export function FriendsPage() {
  const { toast } = useStore();
  const { profile: me, loading, error } = useDiscordProfile();
  const job = useDiscordJob("friends");
  const [list, setList] = useState<DiscordRelation[]>([]);
  const [fetching, setFetching] = useState(false);
  const [tab, setTab] = useState<RelationKind>("friend");
  const [query, setQuery] = useState("");
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [pace, setPace] = useState<DiscordPace>("careful");
  const [asking, setAsking] = useState<Act | null>(null);
  const busy = jobActive(job);

  const load = useCallback(async () => {
    setFetching(true);
    try {
      setList(await api.discordRelations());
    } catch (e) {
      toast(errorText(e), "bad");
    } finally {
      setFetching(false);
    }
  }, [toast]);

  useEffect(() => {
    if (me) load();
  }, [me, load]);

  // When a job ends, the list is read again so it shows what changed.
  const lastState = useRef(job?.state);
  useEffect(() => {
    const was = lastState.current;
    lastState.current = job?.state;
    if (me && (was === "running" || was === "paused") && !jobActive(job)) {
      setPicked(new Set());
      load();
    }
  }, [job, me, load]);

  const count = (k: RelationKind) => list.filter((r) => r.kind === k).length;
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return list.filter(
      (r) =>
        r.kind === tab &&
        (!q || [r.username, r.globalName, r.nickname].some((t) => t?.toLowerCase().includes(q)) || r.id === q),
    );
  }, [list, tab, query]);
  const chosen = shown.filter((r) => picked.has(r.id));
  const allOn = shown.length > 0 && chosen.length === shown.length;

  const toggle = (id: string) =>
    setPicked((p) => {
      const n = new Set(p);
      if (n.has(id)) n.delete(id);
      else n.add(id);
      return n;
    });
  const toggleAll = () =>
    setPicked((p) => {
      const n = new Set(p);
      for (const r of shown) {
        if (allOn) n.delete(r.id);
        else n.add(r.id);
      }
      return n;
    });

  const start = async (act: Act) => {
    setAsking(null);
    const tasks = chosen.map((r) => ({ id: r.id, action: act.action }));
    try {
      await api.discordRelationsStart(tasks, pace);
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  return (
    <div className="page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Friends</h1>
            {me && <Chip>{plural(count("friend"), "friend", "friends")}</Chip>}
          </div>
          <p className="muted">Remove friends, answer requests and unblock people, one at a time or many at once, at a slow pace.</p>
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
        <Panel title="Changes in progress" subtitle={job.label}>
          <JobProgress job={job}>
            <div className="dc-counts small">
              <span>
                <b>{job.done}</b> done
              </span>
              <span>
                <b>{job.failed}</b> failed
              </span>
              <span>
                <b>{Math.max(0, job.total - job.done - job.failed)}</b> left
              </span>
            </div>
          </JobProgress>
        </Panel>
      )}

      {me && (
        <Panel>
          <div className="dc-toolbar">
            <Segmented
              value={tab}
              options={TABS.map((t) => ({ value: t.value, label: `${t.label} ${count(t.value)}` }))}
              onChange={(v) => {
                setTab(v);
                setPicked(new Set());
              }}
            />
          </div>
          <div className="dc-toolbar">
            <input
              className="input grow"
              type="search"
              placeholder="Search by name"
              aria-label="Search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
            <button type="button" className="btn ghost small" disabled={!shown.length} onClick={toggleAll}>
              <Icon name="check" size={14} /> {allOn ? "Select none" : "Select all"}
            </button>
          </div>
          <div className="dc-toolbar">
            <span className="muted small">{chosen.length ? `${chosen.length} selected` : "Nobody selected"}</span>
            <span style={{ flex: 1 }} />
            <span className="muted small">Pace</span>
            <PacePicker value={pace} onChange={setPace} />
            {ACTS[tab].map((a) => (
              <button
                key={a.button}
                type="button"
                className={`btn small ${a.danger ? "danger" : "primary"}`}
                disabled={!chosen.length || busy}
                onClick={() => setAsking(a)}
              >
                {a.button}
              </button>
            ))}
          </div>
          <div className="dc-list" role="list">
            {shown.map((r) => (
              <label key={r.id} className={`dc-item ${picked.has(r.id) ? "on" : ""}`} role="listitem">
                <input type="checkbox" checked={picked.has(r.id)} onChange={() => toggle(r.id)} />
                <Avatar url={r.avatarUrl} name={r.globalName ?? r.username} size={32} />
                <span className="dc-item-text">
                  <span className="dc-item-name">{r.nickname ?? r.globalName ?? r.username}</span>
                  <span className="muted small">@{r.username}</span>
                </span>
              </label>
            ))}
            {!shown.length && <p className="muted dc-empty">{fetching ? "Reading your list." : query ? "Nobody matches." : "Nobody here."}</p>}
          </div>
        </Panel>
      )}

      {asking && (
        <Confirm title={asking.title(chosen.length)} yes={asking.button} danger={asking.danger} onYes={() => start(asking)} onNo={() => setAsking(null)}>
          <p className="muted">{asking.text}</p>
          <p className="muted">
            Akmē goes one by one, slowly, so Discord does not see a burst. At this pace it takes {minutes(chosen.length, pace)}. You can pause or
            stop at any time, and it keeps going if you leave this page.
          </p>
        </Confirm>
      )}
    </div>
  );
}
