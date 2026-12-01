import { useEffect, useRef, useState } from "react";
import type { CursorDesign, CursorSettings, CursorStatus, PackFile } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { CURSOR_ROLES, drawCursor, renderCursors } from "../lib/cursors";
import { Icon } from "../components/Icon";
import { Chip, Panel, Segmented, Slider } from "../components/ui";

const DESIGNS: { value: CursorDesign; label: string }[] = [
  { value: "classic", label: "Classic" },
  { value: "sharp", label: "Sharp" },
  { value: "round", label: "Round" },
  { value: "dot", label: "Dot" },
];

const FILLS = [
  { hex: "#ffffff", name: "White" },
  { hex: "#101216", name: "Black" },
  { hex: "#efe6c8", name: "Moonlight" },
  { hex: "#7dffa0", name: "Green" },
  { hex: "#6fe3ff", name: "Cyan" },
  { hex: "#ffe14d", name: "Yellow" },
  { hex: "#ff9d5c", name: "Orange" },
  { hex: "#ff5c6c", name: "Red" },
  { hex: "#ff7ad1", name: "Pink" },
  { hex: "#a78bfa", name: "Violet" },
];

const EDGES = [
  { hex: "#101216", name: "Black" },
  { hex: "#ffffff", name: "White" },
  { hex: "#3b2a12", name: "Brown" },
  { hex: "#0b3d2e", name: "Dark green" },
  { hex: "#0c2f55", name: "Dark blue" },
  { hex: "#4a1030", name: "Dark red" },
];

/** The files of a pointer pack Akmē reads: the pointers and what says which is which. */
const PACK_FILE = /\.(cur|ani|inf)$|(^|\/)theme\.json$/i;
const MAX_FILE = 4 << 20;
const MAX_PACK = 64 << 20;

function base64Of(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(",", 2)[1] ?? "");
    reader.onerror = () => reject(new Error(`Akmē could not read ${file.name}.`));
    reader.readAsDataURL(file);
  });
}

/** The folder picked, as its name and the files Akmē needs from it. */
async function readPack(list: FileList): Promise<{ folder: string; files: PackFile[] }> {
  const all = Array.from(list);
  const folder = (all[0]?.webkitRelativePath || "").split("/")[0] || "Imported pointer";
  const files: PackFile[] = [];
  let total = 0;
  for (const f of all) {
    const path = f.webkitRelativePath || f.name;
    if (!PACK_FILE.test(path) || f.size > MAX_FILE) continue;
    total += f.size;
    if (total > MAX_PACK) throw new Error("This folder is too big for a pointer pack.");
    files.push({ path, data: await base64Of(f) });
  }
  if (!files.length) throw new Error("Akmē found no Windows pointer files (.cur or .ani) in this folder.");
  return { folder, files };
}

/** One pointer, drawn sharp whatever the screen scale. */
function Sample({ role, look, px }: { role: string; look: CursorSettings; px: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const real = Math.round(px * (window.devicePixelRatio || 1));
    canvas.width = real;
    canvas.height = real;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, real, real);
    drawCursor(ctx, role, look, real);
  }, [role, look, px]);
  return <canvas ref={ref} style={{ width: px, height: px }} aria-hidden="true" />;
}

function Swatches({ label, value, colors, onChange }: { label: string; value: string; colors: { hex: string; name: string }[]; onChange: (hex: string) => void }) {
  return (
    <div className="fps-field">
      <span className="row-title">{label}</span>
      <div className="swatches">
        {colors.map((c) => (
          <button
            key={c.hex}
            type="button"
            className={`swatch ${value.toLowerCase() === c.hex ? "active" : ""}`}
            style={{ background: c.hex }}
            title={c.name}
            aria-label={`${label}: ${c.name}`}
            onClick={() => onChange(c.hex)}
          />
        ))}
        <label className="swatch custom" title="Any colour">
          <input type="color" value={value} onChange={(e) => onChange(e.target.value)} aria-label={`${label}: any colour`} />
        </label>
      </div>
    </div>
  );
}

export function CursorPage() {
  const { settings, update, toast } = useStore();
  const look = settings.cursor;
  const [applied, setApplied] = useState(false);
  const [pack, setPack] = useState<string | null>(null);
  const [busy, setBusy] = useState<"apply" | "import" | "reset" | null>(null);
  const picker = useRef<HTMLInputElement>(null);
  // What the pointer in use was drawn from, to tell when the settings moved on.
  const [inUse, setInUse] = useState<string | null>(null);

  const show = (s: CursorStatus) => {
    setApplied(s.applied);
    setPack(s.pack);
  };

  useEffect(() => {
    api.cursorStatus().then(show).catch(() => {});
    // React has no prop for picking a folder.
    picker.current?.setAttribute("webkitdirectory", "");
  }, []);

  const edit = (patch: Partial<CursorSettings>) => update((s) => ({ ...s, cursor: { ...s.cursor, ...patch } }));
  const key = JSON.stringify(look);

  const apply = async () => {
    setBusy("apply");
    try {
      const s = await api.cursorApply(renderCursors(look), look.size);
      show(s);
      setInUse(key);
      toast("Your pointer is in use.", "good");
    } catch (e) {
      toast(errorText(e), "bad");
    }
    setBusy(null);
  };

  const reset = async () => {
    setBusy("reset");
    try {
      const s = await api.cursorReset();
      show(s);
      setInUse(null);
      toast("The Windows pointer is back.", "good");
    } catch (e) {
      toast(errorText(e), "bad");
    }
    setBusy(null);
  };

  const importPack = async (list: FileList | null) => {
    if (!list?.length) return;
    setBusy("import");
    try {
      const { folder, files } = await readPack(list);
      const s = await api.cursorImport(folder, files);
      show(s);
      setInUse(null);
      toast(`${s.pack ?? folder} is your pointer now.`, "good");
    } catch (e) {
      toast(errorText(e), "bad");
    }
    if (picker.current) picker.current.value = "";
    setBusy(null);
  };

  const drawnInUse = applied && !pack && inUse === key;
  const shown = Math.min(128, Math.max(32, Math.round(look.size / 16) * 16));

  return (
    <div className="page cursor-page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Cursor</h1>
            <Chip tone={applied ? "good" : "plain"}>{pack ? `${pack} in use` : applied ? "Akmē pointer in use" : "Windows pointer"}</Chip>
          </div>
          <p className="muted">
            Draw a pointer here or bring one you downloaded, and Akmē makes it your Windows pointer. The pointer you had is saved the first time and one press puts it back.
          </p>
        </div>
        <div className="hero-actions">
          <button type="button" className="btn primary" disabled={!!busy || drawnInUse} onClick={apply}>
            <Icon name="cursor" size={15} /> {busy === "apply" ? "Applying..." : drawnInUse ? "In use" : "Use this pointer"}
          </button>
          <button type="button" className="btn ghost" disabled={!!busy || !applied} onClick={reset}>
            <Icon name="reset" size={15} /> Back to the Windows pointer
          </button>
        </div>
      </section>

      <div className="xh-grid">
        <Panel title="Look" subtitle="Changes show in the preview. Nothing touches Windows until you press Use this pointer.">
          <div className="fps-field first">
            <span className="row-title">Shape</span>
            <Segmented value={look.design} options={DESIGNS} onChange={(v) => edit({ design: v as CursorDesign })} />
          </div>
          <Swatches label="Colour" value={look.color} colors={FILLS} onChange={(hex) => edit({ color: hex })} />
          <Swatches label="Outline" value={look.outline} colors={EDGES} onChange={(hex) => edit({ outline: hex })} />
          <Slider label="Size" value={look.size} min={32} max={128} step={16} def={32} unit=" px" onChange={(v) => edit({ size: v })} />
          <p className="muted small" style={{ marginTop: 8 }}>
            Same as size {Math.round((look.size - 32) / 16) + 1} in Windows settings. 32 px is size 1, 48 px is size 2, 64 px is size 3
          </p>
        </Panel>

        <Panel title="Preview" subtitle="The ten pointers that change, over a light and a dark background. The two big ones are at the size you picked.">
          <div className="cursor-stage">
            <div className="cursor-big light">
              <Sample role="Arrow" look={look} px={shown} />
            </div>
            <div className="cursor-big dark">
              <Sample role="Arrow" look={look} px={shown} />
            </div>
          </div>
          <div className="cursor-grid">
            {CURSOR_ROLES.map((r) => (
              <div className="cursor-cell" key={r.role}>
                <div className="cursor-pair">
                  <span className="light">
                    <Sample role={r.role} look={look} px={32} />
                  </span>
                  <span className="dark">
                    <Sample role={r.role} look={look} px={32} />
                  </span>
                </div>
                <span className="muted small">{r.label}</span>
              </div>
            ))}
          </div>
          <p className="muted small games-note">The busy and working circles stay the Windows ones. Games that draw their own pointer keep it.</p>
        </Panel>
      </div>

      <Panel
        title="Your own pointer"
        subtitle="Got a pointer pack from a website? Pick its folder. Akmē finds the .cur and .ani files and which pointer each one is, from the pack's theme.json or install .inf, or from the file names."
      >
        <div className="cursor-import">
          <button type="button" className="btn" disabled={!!busy} onClick={() => picker.current?.click()}>
            <Icon name="folder" size={15} /> {busy === "import" ? "Importing..." : "Pick a pointer folder"}
          </button>
          <span className="muted small">{pack ? `In use: ${pack}` : "Animated pointers keep moving. The size stays the one set in Windows."}</span>
          <input ref={picker} type="file" multiple hidden onChange={(e) => importPack(e.target.files)} />
        </div>
      </Panel>
    </div>
  );
}
