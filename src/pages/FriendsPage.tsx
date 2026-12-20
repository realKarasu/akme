import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { DiscordGuild, DiscordPace, DiscordRelation, RelationKind, RelationTask } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { Icon } from "../components/Icon";
import { Chip, Panel, Segmented } from "../components/ui";
import { Avatar, Confirm, JobProgress, PacePicker, SignInFirst, jobActive, useDiscordJob, useDiscordProfile } from "../components/Discord";

type Tab = RelationKind | "server";

const TABS: { value: RelationKind; label: string }[] = [
  { value: "friend", label: "Friends" },
  { value: "incoming", label: "Received" },
  { value: "outgoing", label: "Sent" },
  { value: "blocked", label: "Blocked" },
];

/** One line of the list, a person or a server. locked rows cannot be picked. */
type Row = { id: string; name: string; sub: string; avatarUrl: string | null; search: string; locked: boolean };

type Act = { action: RelationTask["action"]; button: string; title: (n: number) => string; text: string; danger: boolean };

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

const ACTS: Record<Tab, Act[]> = {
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
  server: [
    {
      action: "leave",
      button: "Leave",
      title: (n) => `Leave ${plural(n, "server", "servers")}?`,
      text: "Discord does not announce it, but to come back you need a new invite.",
      danger: true,
    },
  ],
};

const SECONDS_EACH: Record<DiscordPace, number> = { careful: 3.75, normal: 2 };

function minutes(n: number, pace: DiscordPace) {
  const s = Math.round(n * SECONDS_EACH[pace]);
  return s < 60 ? "under a minute" : `about ${Math.round(s / 60)} min`;
}

export function FriendsPage({ servers }: { servers: boolean }) {
  const { toast } = useStore();
  const { profile: me, loading, error } = useDiscordProfile();
  const job = useDiscordJob("friends");
  const [list, setList] = useState<DiscordRelation[]>([]);
  const [guilds, setGuilds] = useState<DiscordGuild[]>([]);
  const [fetching, setFetching] = useState(false);
  const [relation, setRelation] = useState<RelationKind>("friend");
  const tab = servers ? "server" : relation;
  const [query, setQuery] = useState("");
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [pace, setPace] = useState<DiscordPace>("careful");
  const [asking, setAsking] = useState<Act | null>(null);
  const busy = jobActive(job);

  const load = useCallback(async () => {
    setFetching(true);
    try {
      if (servers) setGuilds(await api.discordGuilds());
      else setList(await api.discordRelations());
    } catch (e) {
      toast(errorText(e), "bad");
    } finally {
      setFetching(false);
    }
  }, [toast, servers]);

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
    const rows: Row[] =
      tab === "server"
        ? guilds.map((g) => ({
            id: g.id,
            name: g.name,
            sub: g.owner ? "You own it, so you cannot leave" : g.members != null ? plural(g.members, "member", "members") : "",
            avatarUrl: g.iconUrl,
            search: g.name.toLowerCase(),
            locked: g.owner,
          }))
        : list
            .filter((r) => r.kind === tab)
            .map((r) => ({
              id: r.id,
              name: r.nickname ?? r.globalName ?? r.username,
              sub: `@${r.username}`,
              avatarUrl: r.avatarUrl,
              search: [r.username, r.globalName, r.nickname].join(" ").toLowerCase(),
              locked: false,
            }));
    const q = query.trim().toLowerCase();
    return rows.filter((r) => !q || r.search.includes(q) || r.id === q);
  }, [list, guilds, tab, query]);
  const open = shown.filter((r) => !r.locked);
  const chosen = open.filter((r) => picked.has(r.id));
  const allOn = open.length > 0 && chosen.length === open.length;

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
      for (const r of open) {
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
      setPicked(new Set());
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  return (
    <div className="page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>{servers ? "Servers" : "Friends"}</h1>
            {me && <Chip>{servers ? plural(guilds.length, "server", "servers") : plural(count("friend"), "friend", "friends")}</Chip>}
          </div>
          <p className="muted">{servers
            ? "Select the servers you want to leave. You will need an invite to rejoin."
            : "Remove friends, answer requests and unblock people, one at a time or in bulk."}</p>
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
          {!servers && (
            <Segmented
              value={relation}
              options={TABS.map((t) => ({ value: t.value, label: `${t.label} ${count(t.value)}` }))}
              onChange={(v) => {
                setRelation(v);
                setPicked(new Set());
              }}
            />
          )}
          <div className="dc-toolbar">
            <input
              className="input grow"
              type="search"
              placeholder="Search by name"
              aria-label="Search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
            <button type="button" className="btn ghost small" disabled={!open.length} onClick={toggleAll}>
              <Icon name="check" size={14} /> {allOn ? "Select none" : "Select all"}
            </button>
          </div>
          <div className="dc-toolbar">
            <span className="muted small">{chosen.length ? `${chosen.length} selected` : "Nothing selected"}</span>
            <span style={{ flex: 1 }} />
            <span className="muted small">Pace</span>
            <PacePicker value={pace} onChange={setPace} />
            {ACTS[tab].map((a) => (
              <button
                key={a.button}
                type="button"
                className={`btn small ${a.danger ? "danger" : "primary"}`}
                disabled={!chosen.length}
                onClick={() => setAsking(a)}
              >
                {a.button}
              </button>
            ))}
          </div>
          <div className="dc-list" role="list">
            {shown.map((r) => (
              <label key={r.id} className={`dc-item ${picked.has(r.id) ? "on" : ""}`} role="listitem">
                <input type="checkbox" checked={picked.has(r.id)} disabled={r.locked} onChange={() => toggle(r.id)} />
                <Avatar url={r.avatarUrl} name={r.name} size={32} />
                <span className="dc-item-text">
                  <span className="dc-item-name">{r.name}</span>
                  <span className="muted small">{r.sub}</span>
                </span>
              </label>
            ))}
            {!shown.length && <p className="muted dc-empty">{fetching ? "Reading your list." : query ? "Nothing matches." : "Nothing here."}</p>}
          </div>
        </Panel>
      )}

      {asking && (
        <Confirm title={asking.title(chosen.length)} yes={asking.button} danger={asking.danger} onYes={() => start(asking)} onNo={() => setAsking(null)}>
          <p className="muted">{asking.text}</p>
          {busy ? (
            <p className="muted">They are added to the changes in progress, at the pace already chosen.</p>
          ) : (
            <p className="muted">
              Akmē goes one by one, slowly, so Discord does not see a burst. At this pace it takes {minutes(chosen.length, pace)}. You can pause
              or stop at any time, and it keeps going if you leave this page.
            </p>
          )}
        </Confirm>
      )}
    </div>
  );
}
