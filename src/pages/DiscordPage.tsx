import { useEffect, useRef, useState } from "react";
import type { DiscordPresence, DiscordProfile } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { Icon } from "../components/Icon";
import { Chip, Panel, Segmented } from "../components/ui";
import { Avatar, Confirm, useDiscordProfile } from "../components/Discord";

const PRESENCES: { value: DiscordPresence; label: string }[] = [
  { value: "online", label: "Online" },
  { value: "idle", label: "Idle" },
  { value: "dnd", label: "Do not disturb" },
  { value: "invisible", label: "Invisible" },
];

const PICTURE = /^image\/(png|jpeg|gif|webp)$/;
const MAX_PICTURE = 8 << 20;

function dataUri(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(new Error(`Akmē could not read ${file.name}.`));
    reader.readAsDataURL(file);
  });
}

function SignIn({ onDone }: { onDone: (p: DiscordProfile) => void }) {
  const { toast } = useStore();
  const [token, setToken] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async () => {
    setBusy(true);
    setError(null);
    try {
      const p = await api.discordSignIn(token);
      setToken("");
      onDone(p);
      toast(`Signed in as ${p.globalName ?? p.username}.`, "good");
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Panel title="Sign in with your token" subtitle="Akmē uses your own Discord account, the way the Discord website does.">
      <div className="dc-form">
        <p className="muted small dc-warn">
          Discord does not allow apps to act as your account. Using this can get your account limited or banned. You take that risk.
        </p>
        <p className="muted small">
          Akmē keeps the token in Windows Credential Manager, sends it only to discord.com and never shows it again. Anyone with your token
          can use your account: never share it.
        </p>
        <form
          className="dc-line"
          onSubmit={(e) => {
            e.preventDefault();
            if (token.trim() && !busy) submit();
          }}
        >
          <input
            className="input"
            type="password"
            autoComplete="off"
            spellCheck={false}
            placeholder="Paste your token"
            aria-label="Discord token"
            value={token}
            onChange={(e) => setToken(e.target.value)}
          />
          <button type="submit" className="btn primary" disabled={busy || !token.trim()}>
            {busy ? "Checking" : "Sign in"}
          </button>
        </form>
        {error && <p className="dc-error small">{error}</p>}
      </div>
    </Panel>
  );
}

function StatusPanel({ me, onChange }: { me: DiscordProfile; onChange: (p: DiscordProfile) => void }) {
  const { toast } = useStore();
  const [presence, setPresence] = useState<DiscordPresence>(me.status ?? "online");
  const [text, setText] = useState(me.customText ?? "");
  const [emoji, setEmoji] = useState(me.customEmoji ?? "");
  const [busy, setBusy] = useState(false);

  const save = async (next: DiscordPresence, t: string, em: string) => {
    setBusy(true);
    try {
      onChange(await api.discordSetPresence(next, t, em));
      toast("Status saved.", "good");
    } catch (e) {
      toast(errorText(e), "bad");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Panel title="Status" subtitle="What your friends see next to your name.">
      <div className="dc-form">
        <Segmented
          value={presence}
          options={PRESENCES}
          onChange={(v) => {
            setPresence(v);
            save(v, text, emoji);
          }}
        />
        <label className="field">
          <span className="row-title">Custom status</span>
          <div className="dc-line">
            <input
              className="input"
              style={{ flex: "0 0 64px", minWidth: 0 }}
              maxLength={8}
              placeholder="Emoji"
              aria-label="Custom status emoji"
              value={emoji}
              onChange={(e) => setEmoji(e.target.value)}
            />
            <input className="input" maxLength={128} placeholder="Nothing set" value={text} onChange={(e) => setText(e.target.value)} />
          </div>
        </label>
        <div className="hero-actions">
          <button type="button" className="btn primary small" disabled={busy} onClick={() => save(presence, text, emoji)}>
            Save status
          </button>
          <button
            type="button"
            className="btn ghost small"
            disabled={busy || (!text && !emoji)}
            onClick={() => {
              setText("");
              setEmoji("");
              save(presence, "", "");
            }}
          >
            Clear
          </button>
        </div>
      </div>
    </Panel>
  );
}

function ProfilePanel({ me, onChange }: { me: DiscordProfile; onChange: (p: DiscordProfile) => void }) {
  const { toast } = useStore();
  const [name, setName] = useState(me.globalName ?? "");
  const [bio, setBio] = useState(me.bio ?? "");
  const [busy, setBusy] = useState<string | null>(null);
  const file = useRef<HTMLInputElement>(null);

  const run = async (what: string, call: () => Promise<DiscordProfile>, done: string) => {
    setBusy(what);
    try {
      onChange(await call());
      toast(done, "good");
    } catch (e) {
      toast(errorText(e), "bad");
    } finally {
      setBusy(null);
    }
  };

  const pick = async (f: File | undefined) => {
    if (!f) return;
    if (!PICTURE.test(f.type)) return toast("Pick a PNG, JPEG, GIF or WebP picture.", "bad");
    if (f.size > MAX_PICTURE) return toast("This picture is too big. Discord takes up to 8 MB.", "bad");
    const data = await dataUri(f).catch((e) => (toast(errorText(e), "bad"), null));
    if (data) run("avatar", () => api.discordSetAvatar(data), "Picture changed.");
  };

  return (
    <Panel title="Profile" subtitle="Some changes may ask for your password or a captcha. Make those in the Discord app.">
      <div className="dc-form">
        <div className="dc-me">
          <Avatar url={me.avatarUrl} name={me.globalName ?? me.username} size={56} />
          <div className="hero-actions">
            <button type="button" className="btn ghost small" disabled={!!busy} onClick={() => file.current?.click()}>
              <Icon name="image" size={14} /> {busy === "avatar" ? "Uploading" : "Change picture"}
            </button>
          </div>
          <input
            ref={file}
            type="file"
            hidden
            accept="image/png,image/jpeg,image/gif,image/webp"
            onChange={(e) => {
              pick(e.target.files?.[0]);
              e.target.value = "";
            }}
          />
        </div>
        <label className="field">
          <span className="row-title">Display name</span>
          <div className="dc-line">
            <input className="input" maxLength={32} placeholder={me.username} value={name} onChange={(e) => setName(e.target.value)} />
            <button
              type="button"
              className="btn ghost small"
              disabled={!!busy || name.trim() === (me.globalName ?? "")}
              onClick={() => run("name", () => api.discordSetName(name), "Display name saved.")}
            >
              Save
            </button>
          </div>
        </label>
        <label className="field">
          <span className="row-title">About me</span>
          <textarea className="input dc-textarea" maxLength={190} value={bio} onChange={(e) => setBio(e.target.value)} />
        </label>
        <div className="hero-actions">
          <button
            type="button"
            className="btn ghost small"
            disabled={!!busy || bio.trim() === (me.bio ?? "")}
            onClick={() => run("bio", () => api.discordSetBio(bio), "About me saved.")}
          >
            Save about me
          </button>
          <span className="muted small">{bio.length} / 190</span>
        </div>
      </div>
    </Panel>
  );
}

export function DiscordPage() {
  const { toast } = useStore();
  const { profile: me, setProfile, loading, error } = useDiscordProfile();
  const [leaving, setLeaving] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => setNotice(error), [error]);

  const signOut = async () => {
    setLeaving(false);
    try {
      await api.discordSignOut();
      setProfile(null);
      toast("Signed out. Akmē no longer keeps your token.", "good");
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  return (
    <div className="page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Discord</h1>
            {!loading && (me ? <Chip tone="good">Signed in</Chip> : <Chip>Signed out</Chip>)}
          </div>
          <p className="muted">Change your status and profile, tidy your friends list and delete your old messages, from your own account.</p>
        </div>
        {me && (
          <div className="hero-actions">
            <button type="button" className="btn ghost" onClick={() => setLeaving(true)}>
              <Icon name="power" size={16} /> Sign out
            </button>
          </div>
        )}
      </section>

      {loading && <p className="muted">Checking your Discord account.</p>}
      {notice && !me && !loading && <p className="dc-error">{notice}</p>}

      {!loading && !me && (
        <SignIn
          onDone={(p) => {
            setNotice(null);
            setProfile(p);
          }}
        />
      )}

      {me && (
        <>
          <Panel>
            <div className="dc-me">
              <Avatar url={me.avatarUrl} name={me.globalName ?? me.username} size={48} />
              <div className="dc-item-text">
                <span className="dc-me-name">{me.globalName ?? me.username}</span>
                <span className="muted small">
                  @{me.username}
                  {me.customText ? ` · ${me.customEmoji ? `${me.customEmoji} ` : ""}${me.customText}` : ""}
                </span>
              </div>
            </div>
          </Panel>
          <div className="dc-grid">
            <StatusPanel key={`s-${me.id}`} me={me} onChange={setProfile} />
            <ProfilePanel key={`p-${me.id}`} me={me} onChange={setProfile} />
          </div>
        </>
      )}

      {leaving && (
        <Confirm title="Sign out of Discord in Akmē?" yes="Sign out" onYes={signOut} onNo={() => setLeaving(false)}>
          <p className="muted">Akmē forgets your token and stops any friends or messages job. Your Discord app stays signed in.</p>
        </Confirm>
      )}
    </div>
  );
}
