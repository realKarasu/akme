// A pretend Discord account for the browser preview. Nothing here talks to Discord.
import type { DiscordConversation, DiscordGuild, DiscordJob, DiscordLoginEvent, DiscordPace, DiscordProfile, DiscordRelation, RelationTask } from "../types";

let profile: DiscordProfile | null = null;

const person = (id: string, kind: DiscordRelation["kind"], username: string, globalName: string | null = null): DiscordRelation => ({
  id,
  kind,
  username,
  globalName,
  nickname: null,
  avatarUrl: null,
});

let relations: DiscordRelation[] = [
  person("101", "friend", "amber.fox", "Amber"),
  person("102", "friend", "bluejay"),
  person("103", "friend", "cedric_77", "Cedric"),
  person("104", "friend", "dune.walker", "Dune"),
  person("105", "friend", "echo"),
  person("106", "incoming", "fern.leaf", "Fern"),
  person("107", "incoming", "gale"),
  person("108", "outgoing", "harbor", "Harbor"),
  person("109", "blocked", "ivy.spam"),
];

const server = (id: string, name: string, members: number, owner = false): DiscordGuild => ({ id, name, iconUrl: null, owner, members });

let guilds: DiscordGuild[] = [
  server("301", "Indie Game Jam 2024", 1840),
  server("302", "Lofi Study Room", 52310),
  server("303", "My test server", 3, true),
  server("304", "Old school project", 27),
  server("305", "Speedrun Hub", 9120),
];

const conversations: DiscordConversation[] = [
  { id: "201", kind: "dm", name: "Amber", avatarUrl: null, lastMessageId: "3" },
  { id: "202", kind: "group", name: "Amber, Cedric, Dune", avatarUrl: null, lastMessageId: "2" },
  { id: "203", kind: "dm", name: "bluejay", avatarUrl: null, lastMessageId: "1" },
];

const jobs = new Map<string, DiscordJob>();
const timers = new Map<string, number>();
let found = new Map<string, number>();
let relationQueue: RelationTask[] = [];

function emit(job: DiscordJob) {
  jobs.set(job.slot, job);
  window.dispatchEvent(new CustomEvent("akme:discord-job", { detail: job }));
}

function blank(slot: DiscordJob["slot"], kind: DiscordJob["kind"], total: number, channel: string | null, label: string): DiscordJob {
  return { slot, kind, state: "running", channel, label, total, done: 0, failed: 0, found: 0, skipped: 0, seen: 0, etaSecs: null, error: null, slowed: false };
}

function run(job: DiscordJob, stepMs: number, step: (j: DiscordJob) => boolean) {
  window.clearInterval(timers.get(job.slot));
  emit(job);
  const t = window.setInterval(() => {
    const cur = jobs.get(job.slot);
    if (!cur || cur.state !== "running") {
      if (!cur || cur.state !== "paused") window.clearInterval(t);
      return;
    }
    const next = { ...cur };
    const finished = step(next);
    if (finished) {
      next.state = "done";
      next.etaSecs = null;
      window.clearInterval(t);
    }
    emit(next);
  }, stepMs);
  timers.set(job.slot, t);
}

function busy(slot: string) {
  const j = jobs.get(slot);
  if (j && (j.state === "running" || j.state === "paused")) throw new Error("A job is already running here. Stop it first.");
}

const demoProfile = (): DiscordProfile => ({
  id: "1",
  username: "demo.user",
  globalName: "Demo",
  avatarUrl: null,
  bio: "Just testing.",
  status: "online",
  customText: null,
  customEmoji: null,
});

// A checkerboard standing in for the QR code: the preview has no gateway to talk to.
const DEMO_QR = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8" shape-rendering="crispEdges"><rect width="8" height="8" fill="#fff"/>${Array.from(
  { length: 36 },
  (_, i) => ((i * 7) % 3 === 0 ? `<rect x="${1 + (i % 6)}" y="${1 + Math.floor(i / 6)}" width="1" height="1"/>` : ""),
).join("")}</svg>`;

let loginTimers: number[] = [];

function login(e: Partial<DiscordLoginEvent> & Pick<DiscordLoginEvent, "method" | "state">, afterMs: number) {
  const full: DiscordLoginEvent = { qr: null, user: null, avatarUrl: null, profile: null, error: null, ...e };
  loginTimers.push(window.setTimeout(() => window.dispatchEvent(new CustomEvent("akme:discord-login", { detail: full })), afterMs));
}

export const discordDemo = {
  async signIn(token: string): Promise<DiscordProfile> {
    if (token.trim().length < 20) throw new Error("This does not look like a Discord token. Paste it again, without spaces or quotes.");
    profile = demoProfile();
    return profile;
  },
  async qrStart() {
    discordDemo.qrStop();
    login({ method: "qr", state: "starting" }, 0);
    login({ method: "qr", state: "ready", qr: DEMO_QR }, 600);
    login({ method: "qr", state: "scanned", user: "demo.user" }, 4000);
    loginTimers.push(window.setTimeout(() => (profile = demoProfile()), 6500));
    login({ method: "qr", state: "done", profile: demoProfile() }, 6500);
  },
  async qrStop() {
    loginTimers.forEach((t) => window.clearTimeout(t));
    loginTimers = [];
  },
  async webSignIn() {
    profile = demoProfile();
    login({ method: "web", state: "done", profile }, 1500);
  },
  async signOut() {
    profile = null;
    jobs.clear();
  },
  async profile() {
    return profile;
  },
  async setPresence(status: string, text: string, emoji: string): Promise<DiscordProfile> {
    profile = { ...profile!, status: status as DiscordProfile["status"], customText: text.trim() || null, customEmoji: emoji.trim() || null };
    return profile;
  },
  async setName(name: string): Promise<DiscordProfile> {
    profile = { ...profile!, globalName: name.trim() || null };
    return profile;
  },
  async setBio(bio: string): Promise<DiscordProfile> {
    profile = { ...profile!, bio: bio.trim() || null };
    return profile;
  },
  async setAvatar(data: string): Promise<DiscordProfile> {
    profile = { ...profile!, avatarUrl: data };
    return profile;
  },
  async relations() {
    return relations;
  },
  async guilds() {
    return guilds;
  },
  async relationsStart(tasks: RelationTask[], _pace: DiscordPace) {
    const cur = jobs.get("friends");
    const changes = (n: number) => (n === 1 ? "1 change" : `${n} changes`);
    if (cur && (cur.state === "running" || cur.state === "paused")) {
      relationQueue.push(...tasks);
      emit({ ...cur, total: cur.total + tasks.length, label: changes(cur.total + tasks.length) });
      return;
    }
    relationQueue = [...tasks];
    const queue = relationQueue;
    run(blank("friends", "relations", tasks.length, null, changes(tasks.length)), 700, (j) => {
      const t = queue.shift();
      if (t) {
        if (t.action === "leave") guilds = guilds.filter((g) => g.id !== t.id);
        else if (t.action === "accept") relations = relations.map((r) => (r.id === t.id ? { ...r, kind: "friend" } : r));
        else relations = relations.filter((r) => r.id !== t.id);
        j.done += 1;
      }
      j.etaSecs = Math.ceil(queue.length * 0.7);
      return queue.length === 0;
    });
  },
  async conversations() {
    return conversations;
  },
  async scanStart(channel: string, _after: number | null, _before: number | null) {
    busy("messages");
    const label = conversations.find((c) => c.id === channel)?.name ?? `Channel ${channel}`;
    const mine = 40 + (Number(channel.slice(-2)) % 30);
    let pages = 4;
    run(blank("messages", "scan", 0, channel, label), 500, (j) => {
      pages -= 1;
      j.seen += 100;
      j.found = Math.min(mine, j.found + Math.ceil(mine / 4));
      j.skipped += 1;
      if (pages === 0) found = new Map([[channel, j.found]]);
      return pages === 0;
    });
  },
  async deleteStart(channel: string, _pace: DiscordPace) {
    busy("messages");
    const total = found.get(channel);
    if (total === undefined) throw new Error("Count the messages in this conversation first.");
    const prev = jobs.get("messages");
    let left = total;
    run({ ...blank("messages", "delete", total, channel, prev?.label ?? channel), found: total, skipped: prev?.skipped ?? 0 }, 400, (j) => {
      left -= 1;
      j.done += 1;
      j.etaSecs = Math.ceil(left * 1.2);
      if (left === 0) found = new Map();
      return left === 0;
    });
  },
  async control(slot: string, action: string) {
    const j = jobs.get(slot);
    if (!j || (j.state !== "running" && j.state !== "paused")) return;
    if (action === "pause") emit({ ...j, state: "paused" });
    else if (action === "resume") emit({ ...j, state: "running" });
    else {
      window.clearInterval(timers.get(slot));
      emit({ ...j, state: "stopped", etaSecs: null });
    }
  },
  async jobs() {
    return [...jobs.values()];
  },
};
