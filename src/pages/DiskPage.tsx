import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type MouseEvent as ReactMouseEvent } from "react";
import type { DiskChildren, DiskDrive, DiskFile, DiskMapNode, DiskMapView, DiskNode, DiskProgress, DiskSummary, DiskType } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { count, fileSize } from "../lib/format";
import { squarify, type Rect } from "../lib/squarify";
import { Icon } from "../components/Icon";
import { Chip, Panel, Segmented } from "../components/ui";
import "./pc.css";
import "./disk.css";

// ---------------- kinds of files and their colours ----------------

interface Kind {
  id: string;
  label: string;
  color: string;
  exts: string[];
}

const KINDS: Kind[] = [
  { id: "video", label: "Videos", color: "#e07a8c", exts: ["mp4", "mkv", "avi", "mov", "webm", "wmv", "m4v", "flv", "mpg", "mpeg", "m2ts"] },
  { id: "image", label: "Pictures", color: "#e6a35c", exts: ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff", "psd", "raw", "heic", "svg", "ico", "dds", "tga", "exr", "cr2", "nef"] },
  { id: "audio", label: "Music and sound", color: "#d8c75e", exts: ["mp3", "wav", "flac", "ogg", "m4a", "aac", "wma", "opus", "bank", "wem", "bnk"] },
  { id: "archive", label: "Archives and disk images", color: "#8fcf7e", exts: ["zip", "rar", "7z", "tar", "gz", "xz", "bz2", "zst", "iso", "img", "vhd", "vhdx", "wim", "cab", "msi", "esd", "msix", "appx"] },
  { id: "program", label: "Programs and libraries", color: "#5ec7b8", exts: ["exe", "dll", "sys", "node", "so", "dylib", "msp", "mui", "ocx", "drv", "efi", "pdb", "lib", "rlib", "obj"] },
  { id: "game", label: "Game data", color: "#6fa8e8", exts: ["pak", "vpk", "bsa", "ba2", "forge", "bin", "dat", "big", "upk", "uasset", "ucas", "utoc", "unity3d", "assets", "bundle", "arc", "rpf", "wad", "pck", "chunk", "sii", "cache"] },
  { id: "code", label: "Code and text", color: "#9b8cf0", exts: ["js", "mjs", "cjs", "ts", "tsx", "jsx", "json", "xml", "html", "css", "py", "rs", "c", "cpp", "h", "hpp", "cs", "java", "go", "txt", "md", "log", "ini", "cfg", "yml", "yaml", "toml", "map", "lock", "csv", "sql"] },
  { id: "document", label: "Documents", color: "#d48ce0", exts: ["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "epub", "rtf"] },
  { id: "other", label: "Other files", color: "#8d93a3", exts: [] },
];
const OTHER = KINDS[KINDS.length - 1];
const FOLDER_COLOR = "#6b6f80";
const BY_EXT = new Map(KINDS.flatMap((k) => k.exts.map((e) => [e, k] as const)));

function extOf(name: string): string {
  const dot = name.lastIndexOf(".");
  if (dot <= 0 || dot === name.length - 1) return "";
  const ext = name.slice(dot + 1).toLowerCase();
  return ext.length > 12 || ext.includes(" ") ? "" : ext;
}
const kindOf = (ext: string) => BY_EXT.get(ext) ?? OTHER;
const depthColor = (depth: number) => `hsl(${(258 + depth * 47) % 360} 55% ${Math.max(40, 64 - depth * 5)}%)`;

const pct = (part: number, whole: number) => (whole > 0 ? Math.min(100, (part / whole) * 100) : 0);
const pctText = (part: number, whole: number) => {
  const p = pct(part, whole);
  return p >= 10 ? `${p.toFixed(0)}%` : p >= 0.1 ? `${p.toFixed(1)}%` : "< 0.1%";
};
const joinPath = (base: string, names: string[]) => (names.length ? `${base.replace(/\\$/, "")}\\${names.join("\\")}` : base);

// ---------------- the treemap layout ----------------

interface Cell {
  node: DiskMapNode;
  rect: Rect;
  depth: number;
  /** The item of the first level this cell belongs to: a click zooms into it. */
  top: DiskMapNode;
  /** Names from the shown folder down to this item. */
  chain: string[];
  /** A folder drawn as a frame with its own items inside. */
  frame: boolean;
}

const HEAD = 16;

function layout(root: DiskMapNode, w: number, h: number): Cell[] {
  const out: Cell[] = [];
  const place = (items: DiskMapNode[], rect: Rect, total: number, depth: number, top: DiskMapNode | null, chain: string[]) => {
    for (const { item, rect: r } of squarify(items, (c) => c.size, rect, total)) {
      const t = top ?? item;
      const names = [...chain, item.name];
      const nest = item.dir && item.children.length > 0 && r.w >= 36 && r.h >= 36;
      out.push({ node: item, rect: r, depth, top: t, chain: names, frame: nest });
      if (nest) {
        const head = r.h >= 48 && r.w >= 60 ? HEAD : 3;
        place(item.children, { x: r.x + 3, y: r.y + head, w: r.w - 6, h: r.h - head - 3 }, item.size, depth + 1, t, names);
      }
    }
  };
  place(root.children, { x: 0, y: 0, w, h }, root.size, 0, null, []);
  return out;
}

/** The deepest cell under a point: children come after their frame. */
function hit(cells: Cell[], x: number, y: number): Cell | null {
  for (let i = cells.length - 1; i >= 0; i--) {
    const r = cells[i].rect;
    if (x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h) return cells[i];
  }
  return null;
}

function fit(ctx: CanvasRenderingContext2D, text: string, max: number): string | null {
  if (max < 14) return null;
  if (ctx.measureText(text).width <= max) return text;
  let lo = 0;
  let hi = text.length;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (ctx.measureText(text.slice(0, mid) + "...").width <= max) lo = mid;
    else hi = mid - 1;
  }
  return lo >= 2 ? text.slice(0, lo) + "..." : null;
}

type ColorMode = "type" | "depth";

function draw(canvas: HTMLCanvasElement, cells: Cell[], w: number, h: number, mode: ColorMode) {
  const dpr = window.devicePixelRatio || 1;
  canvas.width = Math.max(1, Math.round(w * dpr));
  canvas.height = Math.max(1, Math.round(h * dpr));
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const css = getComputedStyle(canvas);
  const head = css.getPropertyValue("--head").trim() || "#eef0f5";
  const font = css.getPropertyValue("--font").trim() || "sans-serif";
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);
  ctx.textBaseline = "middle";

  for (const c of cells) {
    const { x, y, w: cw, h: ch } = c.rect;
    if (cw < 0.5 || ch < 0.5) continue;
    if (c.frame) {
      ctx.fillStyle = `rgba(255, 255, 255, ${0.025 + Math.min(c.depth, 4) * 0.012})`;
      ctx.fillRect(x + 0.5, y + 0.5, cw - 1, ch - 1);
      ctx.strokeStyle = "rgba(238, 240, 245, 0.14)";
      ctx.lineWidth = 1;
      ctx.strokeRect(x + 0.5, y + 0.5, cw - 1, ch - 1);
      if (ch >= 48 && cw >= 60) {
        ctx.font = `600 11px ${font}`;
        ctx.fillStyle = head;
        const label = fit(ctx, `${c.node.name}  ${fileSize(c.node.size)}`, cw - 10);
        if (label) ctx.fillText(label, x + 5, y + HEAD / 2 + 1);
      }
      continue;
    }
    const color = mode === "depth" ? depthColor(c.depth) : c.node.dir ? FOLDER_COLOR : kindOf(extOf(c.node.name)).color;
    const gx = x + 1;
    const gy = y + 1;
    const gw = Math.max(0.5, cw - 2);
    const gh = Math.max(0.5, ch - 2);
    // A soft light from the top left, so neighbours of the same colour stay apart.
    const g = ctx.createLinearGradient(gx, gy, gx + gw, gy + gh);
    g.addColorStop(0, color);
    g.addColorStop(1, `color-mix(in srgb, ${color} 62%, #000)`);
    ctx.fillStyle = g;
    ctx.fillRect(gx, gy, gw, gh);
    ctx.fillStyle = "rgba(255, 255, 255, 0.10)";
    ctx.fillRect(gx, gy, gw, Math.min(gh, 1));
    if (gw >= 46 && gh >= 18) {
      ctx.font = `500 11px ${font}`;
      ctx.fillStyle = "rgba(11, 13, 20, 0.86)";
      const label = fit(ctx, c.node.name, gw - 8);
      if (label) ctx.fillText(label, gx + 4, gy + Math.min(gh / 2, 10));
    }
  }
}

// The canvas side of the Folders tab.
function Treemap({
  view,
  mode,
  onZoom,
  onMenu,
}: {
  view: DiskMapView;
  mode: ColorMode;
  onZoom: (id: number) => void;
  onMenu: (target: MenuTarget, x: number, y: number) => void;
}) {
  const wrap = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  const [hover, setHover] = useState<{ cell: Cell; x: number; y: number } | null>(null);

  useLayoutEffect(() => {
    const el = wrap.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setSize({ w: Math.floor(el.clientWidth), h: Math.floor(el.clientHeight) }));
    ro.observe(el);
    setSize({ w: Math.floor(el.clientWidth), h: Math.floor(el.clientHeight) });
    return () => ro.disconnect();
  }, []);

  const cells = useMemo(() => (size.w > 0 && size.h > 0 ? layout(view.map, size.w, size.h) : []), [view, size]);

  useEffect(() => {
    if (canvas.current) draw(canvas.current, cells, size.w, size.h, mode);
    setHover(null);
  }, [cells, size, mode]);

  const at = (e: ReactMouseEvent) => {
    const r = wrap.current!.getBoundingClientRect();
    const x = e.clientX - r.left;
    const y = e.clientY - r.top;
    return { x, y, cell: hit(cells, x, y) };
  };

  const shown = view.map.size;
  const rest = shown - view.map.children.reduce((a, c) => a + c.size, 0);
  const tip = hover && {
    left: Math.min(hover.x + 14, size.w - 290),
    top: hover.y + 18 > size.h - 70 ? hover.y - 70 : hover.y + 18,
  };

  return (
    <div
      ref={wrap}
      className="disk-map"
      onMouseMove={(e) => {
        const p = at(e);
        setHover(p.cell ? { cell: p.cell, x: p.x, y: p.y } : null);
      }}
      onMouseLeave={() => setHover(null)}
      onClick={(e) => {
        const p = at(e);
        if (p.cell?.top.dir && p.cell.top.children.length > 0) onZoom(p.cell.top.id);
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        const p = at(e);
        if (!p.cell) return;
        const n = p.cell.node;
        onMenu({ id: n.id, name: n.name, dir: n.dir, size: n.size, path: joinPath(view.path, p.cell.chain) }, e.clientX, e.clientY);
      }}
    >
      <canvas ref={canvas} style={{ width: size.w, height: size.h }} aria-label={`Map of ${view.path}`} role="img" />
      {cells.length === 0 && size.w > 0 && <div className="disk-map-empty muted">{shown > 0 ? "Only very small items here." : "This folder is empty."}</div>}
      {hover && (
        <>
          <div
            className="disk-map-hl"
            style={{ left: hover.cell.rect.x, top: hover.cell.rect.y, width: hover.cell.rect.w, height: hover.cell.rect.h }}
          />
          <div className="disk-tip" style={tip!}>
            <div className="disk-tip-path mono">{joinPath(view.path, hover.cell.chain)}</div>
            <div className="disk-tip-row">
              <b>{fileSize(hover.cell.node.size)}</b>
              <span className="muted">{pctText(hover.cell.node.size, shown)} of this view</span>
            </div>
            <div className="muted small">{hover.cell.top.dir && hover.cell.top.children.length > 0 ? "Click to zoom in, right-click for more." : "Right-click for more."}</div>
          </div>
        </>
      )}
      {rest > shown * 0.002 && cells.length > 0 && <div className="disk-map-note muted small">Small items left blank: {fileSize(rest)}</div>}
    </div>
  );
}

// ---------------- the tree list ----------------

interface MenuTarget {
  id: number;
  name: string;
  dir: boolean;
  size: number;
  path: string;
}

function TreeList({
  scan,
  view,
  rev,
  selected,
  onSelect,
  onZoom,
  onMenu,
}: {
  scan: number;
  view: DiskMapView;
  rev: number;
  selected: number | null;
  onSelect: (t: MenuTarget) => void;
  onZoom: (id: number) => void;
  onMenu: (target: MenuTarget, x: number, y: number) => void;
}) {
  const { toast } = useStore();
  const [kids, setKids] = useState<Map<number, DiskChildren>>(new Map());
  const [open, setOpen] = useState<Set<number>>(new Set());
  const root = view.map.id;

  const load = useCallback(
    async (id: number) => {
      try {
        const c = await api.diskChildren(scan, id);
        setKids((m) => new Map(m).set(id, c));
      } catch (e) {
        toast(errorText(e), "bad");
      }
    },
    [scan, toast],
  );

  // A new folder in view, or an item deleted: start over.
  useEffect(() => {
    setKids(new Map());
    setOpen(new Set());
    load(root);
  }, [root, rev, load]);

  const toggle = (n: DiskNode) => {
    const opening = !open.has(n.id);
    if (opening && !kids.has(n.id)) load(n.id);
    setOpen((s) => {
      const next = new Set(s);
      if (opening) next.add(n.id);
      else next.delete(n.id);
      return next;
    });
  };

  const base = view.map.size;
  const rows: { node: DiskNode; depth: number; path: string }[] = [];
  const extra: { key: string; depth: number; text: string }[] = [];
  const walk = (id: number, depth: number, path: string) => {
    const c = kids.get(id);
    if (!c) {
      if (open.has(id) || id === root) extra.push({ key: `l${id}`, depth, text: "Loading..." });
      return;
    }
    for (const n of c.items) {
      const p = joinPath(path, [n.name]);
      rows.push({ node: n, depth, path: p });
      if (n.dir && open.has(n.id)) walk(n.id, depth + 1, p);
    }
    if (c.more > 0) rows.push({ node: { id: -id - 1, name: `${count(c.more, "smaller item")}`, size: c.moreBytes, files: 0, dir: false, hasChildren: false, denied: false, link: false }, depth, path: "" });
  };
  walk(root, 0, view.path);

  return (
    <div className="disk-tree" role="tree">
      <div className="disk-tree-head muted small">
        <span>Name</span>
        <span>Size</span>
        <span className="disk-col-files">Files</span>
      </div>
      {rows.map(({ node: n, depth, path }) => {
        if (n.id < 0) {
          return (
            <div key={n.id} className="disk-row more" style={{ paddingLeft: 10 + depth * 16 + 20 }}>
              <span className="muted small">{n.name}</span>
              <span className="mono small muted">{fileSize(n.size)}</span>
              <span className="disk-col-files" />
            </div>
          );
        }
        const target: MenuTarget = { id: n.id, name: n.name, dir: n.dir, size: n.size, path };
        const isOpen = open.has(n.id);
        return (
          <div
            key={n.id}
            role="treeitem"
            aria-expanded={n.dir && n.hasChildren ? isOpen : undefined}
            aria-selected={selected === n.id}
            className={`disk-row ${selected === n.id ? "sel" : ""}`}
            style={{ paddingLeft: 10 + depth * 16 }}
            onClick={() => onSelect(target)}
            onDoubleClick={() => n.dir && n.hasChildren && onZoom(n.id)}
            onContextMenu={(e) => {
              e.preventDefault();
              onSelect(target);
              onMenu(target, e.clientX, e.clientY);
            }}
          >
            <span className="disk-name">
              {n.dir && n.hasChildren ? (
                <button
                  type="button"
                  className={`disk-chev ${isOpen ? "open" : ""}`}
                  aria-label={isOpen ? `Collapse ${n.name}` : `Expand ${n.name}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    toggle(n);
                  }}
                >
                  <Icon name="chevron" size={12} />
                </button>
              ) : (
                <span className="disk-chev-space" />
              )}
              <span className="disk-swatch" style={{ background: n.dir ? FOLDER_COLOR : kindOf(extOf(n.name)).color }} />
              <span className="disk-label" title={path}>
                {n.name}
              </span>
              {n.denied && <span className="disk-tag warn">no access</span>}
              {n.link && <span className="disk-tag">link</span>}
            </span>
            <span className="disk-size">
              <span className="mono small">{fileSize(n.size)}</span>
              <span className="disk-bar">
                <span style={{ width: `${pct(n.size, base)}%` }} />
              </span>
            </span>
            <span className="disk-col-files mono small muted">{n.dir ? n.files.toLocaleString("en-US") : ""}</span>
          </div>
        );
      })}
      {extra.map((x) => (
        <div key={x.key} className="disk-row more" style={{ paddingLeft: 10 + x.depth * 16 + 20 }}>
          <span className="muted small">{x.text}</span>
        </div>
      ))}
    </div>
  );
}

// ---------------- the page ----------------

type Tab = "folders" | "files" | "types";

// The scan outlives the page: switching pages and coming back finds it again.
let lastSummary: DiskSummary | null = null;
let pending: { path: string; promise: Promise<DiskSummary> } | null = null;

export function DiskPage() {
  const { toast, info } = useStore();
  const mac = info.platform === "macos";
  const bin = mac ? "Trash" : "Recycle Bin";
  const finder = mac ? "Show in Finder" : "Open in Explorer";
  const [drives, setDrives] = useState<DiskDrive[] | null>(null);
  const [summary, setSummary] = useState<DiskSummary | null>(lastSummary);
  const [scanning, setScanning] = useState<string | null>(pending?.path ?? null);
  const [progress, setProgress] = useState<DiskProgress | null>(null);
  const [tab, setTab] = useState<Tab>("folders");
  const [mode, setMode] = useState<ColorMode>("type");
  const [focus, setFocus] = useState(0);
  const [view, setView] = useState<DiskMapView | null>(null);
  const [rev, setRev] = useState(0);
  const [selected, setSelected] = useState<MenuTarget | null>(null);
  const [menu, setMenu] = useState<{ target: MenuTarget; x: number; y: number } | null>(null);
  const [confirm, setConfirm] = useState<MenuTarget | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [largest, setLargest] = useState<DiskFile[] | null>(null);
  const [types, setTypes] = useState<DiskType[] | null>(null);
  const [admin, setAdmin] = useState(false);

  const loadDrives = useCallback(() => {
    api
      .diskDrives()
      .then(setDrives)
      .catch(() => setDrives([]));
  }, []);
  useEffect(loadDrives, [loadDrives]);

  useEffect(() => api.onDiskProgress(setProgress), []);

  const forget = useCallback(() => {
    lastSummary = null;
    setSummary(null);
    setView(null);
    setLargest(null);
    setTypes(null);
    setSelected(null);
  }, []);

  const lost = useCallback(
    (e: unknown) => {
      const text = errorText(e);
      toast(text, "bad");
      if (text.includes("no longer in memory")) forget();
    },
    [toast, forget],
  );

  const follow = useCallback(
    async (path: string, promise: Promise<DiskSummary>) => {
      setScanning(path);
      setProgress(null);
      try {
        const s = await promise;
        lastSummary = s;
        setSummary(s);
        setFocus(0);
        setRev((r) => r + 1);
        setLargest(null);
        setTypes(null);
        setSelected(null);
        setTab("folders");
      } catch (e) {
        const text = errorText(e);
        if (text !== "Scan stopped.") toast(text, "bad");
      } finally {
        if (pending?.promise === promise) pending = null;
        setScanning(null);
      }
    },
    [toast],
  );

  // Back on the page while a scan still runs: wait for it again.
  useEffect(() => {
    if (pending) follow(pending.path, pending.promise);
  }, [follow]);

  const start = (path: string) => {
    if (pending) return;
    forget();
    const promise = api.diskScan(path);
    pending = { path, promise };
    follow(path, promise);
  };

  const pick = async () => {
    try {
      const path = await api.diskPickFolder();
      if (path) start(path);
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  const scanId = summary?.scan ?? 0;

  useEffect(() => {
    if (!scanId) return;
    let live = true;
    api
      .diskMap(scanId, focus)
      .then((v) => live && setView(v))
      .catch((e) => live && lost(e));
    return () => {
      live = false;
    };
  }, [scanId, focus, rev, lost]);

  useEffect(() => {
    if (!scanId) return;
    if (tab === "files" && !largest) api.diskLargest(scanId).then(setLargest).catch(lost);
    if (tab === "types" && !types) api.diskTypes(scanId).then(setTypes).catch(lost);
  }, [scanId, tab, largest, types, lost]);

  // The menu closes on any click elsewhere and on Escape.
  useEffect(() => {
    if (!menu) return;
    const close = () => setMenu(null);
    const key = (e: KeyboardEvent) => e.key === "Escape" && close();
    window.addEventListener("click", close);
    window.addEventListener("blur", close);
    window.addEventListener("keydown", key);
    return () => {
      window.removeEventListener("click", close);
      window.removeEventListener("blur", close);
      window.removeEventListener("keydown", key);
    };
  }, [menu]);

  useEffect(() => {
    if (!confirm) return;
    const key = (e: KeyboardEvent) => e.key === "Escape" && !deleting && setConfirm(null);
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [confirm, deleting]);

  const openMenu = (target: MenuTarget, x: number, y: number) =>
    setMenu({ target, x: Math.min(x, window.innerWidth - 230), y: Math.min(y, window.innerHeight - 150) });

  const reveal = async (t: MenuTarget) => {
    try {
      await api.diskReveal(scanId, t.id);
    } catch (e) {
      lost(e);
    }
  };

  const remove = async () => {
    if (!confirm || !summary) return;
    const t = confirm;
    setDeleting(true);
    try {
      const r = await api.diskDelete(scanId, t.id);
      toast(`${t.name} is in the ${bin}. ${fileSize(r.freed)} freed once you empty it.`, "good");
      const s = { ...summary, root: r.root };
      lastSummary = s;
      setSummary(s);
      setSelected(null);
      setLargest(null);
      setTypes(null);
      // When the folder in view was inside what went away, show its parent.
      const at = view?.trail.findIndex((c) => c.id === t.id) ?? -1;
      if (at > 0 && view) setFocus(view.trail[at - 1].id);
      setRev((n) => n + 1);
      setConfirm(null);
    } catch (e) {
      lost(e);
      setConfirm(null);
    } finally {
      setDeleting(false);
    }
  };

  const restartAdmin = async () => {
    setAdmin(true);
    try {
      await api.restartAdmin("disk");
    } catch (e) {
      toast(errorText(e), "bad");
      setAdmin(false);
    }
  };

  // ---------------- while scanning ----------------

  if (scanning) {
    return (
      <div className="page disk-page">
        <section className="hero panel">
          <div className="hero-text">
            <div className="hero-title">
              <h1>Disk space</h1>
              <Chip tone="accent">Scanning</Chip>
            </div>
            <p className="muted">
              Reading every folder of <span className="mono">{scanning}</span>. A whole drive takes from a few seconds to a few minutes.
            </p>
            <div className="disk-progress">
              <div className="disk-progress-bar">
                <span />
              </div>
              <div className="pc-stats">
                <Chip>{count(progress?.files ?? 0, "file")}</Chip>
                <Chip>{count(progress?.folders ?? 0, "folder")}</Chip>
                <Chip>{fileSize(progress?.bytes ?? 0)}</Chip>
                <Chip>{(progress?.seconds ?? 0).toFixed(1)} s</Chip>
              </div>
              <div className="disk-current mono small muted" title={progress?.current}>
                {progress?.current || "Starting..."}
              </div>
            </div>
          </div>
          <div className="hero-actions">
            <button type="button" className="btn" onClick={() => api.diskCancel()}>
              <Icon name="close" size={15} /> Stop
            </button>
          </div>
        </section>
      </div>
    );
  }

  // ---------------- choosing what to scan ----------------

  if (!summary) {
    return (
      <div className="page disk-page">
        <section className="hero panel">
          <div className="hero-text">
            <div className="hero-title">
              <h1>Disk space</h1>
            </div>
            <p className="muted">See what fills a drive or a folder: the biggest folders as a map of boxes, the largest files and the space each file type takes. Pick a drive below to start.</p>
          </div>
          <div className="hero-actions">
            <button type="button" className="btn primary" onClick={pick}>
              <Icon name="folder" size={15} /> Pick a folder
            </button>
            <button type="button" className="btn ghost" onClick={loadDrives}>
              <Icon name="reset" size={15} /> Refresh drives
            </button>
          </div>
        </section>

        <div className="disk-drives">
          {drives === null && <p className="muted small">Looking for drives...</p>}
          {drives?.length === 0 && <p className="muted small">No drive found. Pick a folder instead.</p>}
          {drives?.map((d) => {
            const used = d.total - d.free;
            const full = pct(used, d.total);
            return (
              <button type="button" key={d.path} className="disk-drive panel" onClick={() => start(d.path)}>
                <div className="disk-drive-top">
                  <span className="disk-drive-letter">{mac ? d.label : d.path.replace(/\\$/, "")}</span>
                  <span className="disk-drive-name">{mac ? (d.removable ? "External drive" : "Start disk") : d.label || (d.removable ? "Removable drive" : "Local disk")}</span>
                  {d.removable && <Chip>Removable</Chip>}
                  <span className="muted small mono">{d.fs}</span>
                </div>
                <div className={`disk-drive-bar ${full > 90 ? "full" : ""}`}>
                  <span style={{ width: `${full}%` }} />
                </div>
                <div className="muted small">
                  {fileSize(d.free)} free of {fileSize(d.total)}
                </div>
                <span className="disk-drive-go small">Scan</span>
              </button>
            );
          })}
        </div>
      </div>
    );
  }

  // ---------------- results ----------------

  const root = summary.root;
  const sel = selected;
  const totalTypes = types?.reduce((a, t) => a + t.bytes, 0) ?? 0;
  const kindTotals = KINDS.map((k) => ({ kind: k, bytes: types?.filter((t) => kindOf(t.ext) === k).reduce((a, t) => a + t.bytes, 0) ?? 0 })).filter((k) => k.bytes > 0);

  return (
    <div className="page disk-page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Disk space</h1>
            <Chip tone="accent">{fileSize(root.size)}</Chip>
          </div>
          <p className="muted mono disk-path" title={summary.path}>
            {summary.path}
          </p>
          <div className="pc-stats">
            <Chip>{count(root.files, "file")}</Chip>
            <Chip>{count(summary.folders, "folder")}</Chip>
            <Chip>Scanned in {summary.seconds.toFixed(1)} s</Chip>
            {summary.denied > 0 && <Chip tone="warn">{count(summary.denied, "folder")} without access</Chip>}
          </div>
        </div>
        <div className="hero-actions">
          <button type="button" className="btn primary" onClick={() => start(summary.path)}>
            <Icon name="reset" size={15} /> Scan again
          </button>
          <button
            type="button"
            className="btn ghost"
            onClick={() => {
              forget();
              loadDrives();
            }}
          >
            <Icon name="folder" size={15} /> Scan something else
          </button>
        </div>
      </section>

      {summary.denied > 0 && !summary.admin && (
        <div className="pc-admin panel">
          <div className="row-text">
            <div className="row-title">{summary.denied === 1 ? "One folder could not be opened" : `${summary.denied.toLocaleString("en-US")} folders could not be opened`}</div>
            <div className="muted small">
              {mac
                ? "Their size is missing from the totals. With Full Disk Access Akmē can read most of them: turn Akmē on in Privacy & Security, then scan again."
                : "Their size is missing from the totals. As administrator Akmē can read most of them: Windows asks for permission, then Akmē opens again on this page."}
            </div>
          </div>
          {mac ? (
            <button type="button" className="btn" onClick={() => api.openFullDiskAccess().catch((e) => toast(errorText(e), "bad"))}>
              Open System Settings
            </button>
          ) : (
            <button type="button" className="btn" disabled={admin} onClick={restartAdmin}>
              Restart as administrator
            </button>
          )}
        </div>
      )}

      <div className="disk-bar-row">
        <Segmented<Tab>
          value={tab}
          onChange={setTab}
          options={[
            { value: "folders", label: "Folders" },
            { value: "files", label: "Largest files" },
            { value: "types", label: "By type" },
          ]}
        />
        {tab === "folders" && (
          <div className="disk-tools">
            <span className="muted small">Colour by</span>
            <Segmented<ColorMode>
              small
              value={mode}
              onChange={setMode}
              options={[
                { value: "type", label: "Type" },
                { value: "depth", label: "Depth" },
              ]}
            />
          </div>
        )}
      </div>

      {tab === "folders" && (
        <>
          <nav className="disk-crumbs" aria-label="Folder path">
            <button type="button" className="btn small ghost" disabled={!view || view.trail.length < 2} onClick={() => view && setFocus(view.trail[view.trail.length - 2].id)} aria-label="Up one folder">
              <Icon name="chevron" size={12} className="disk-up" /> Up
            </button>
            {view?.trail.map((c, i) => (
              <span key={c.id} className="disk-crumb">
                {i > 0 && <span className="muted">/</span>}
                <button type="button" className={i === view.trail.length - 1 ? "current" : ""} onClick={() => setFocus(c.id)}>
                  {i === 0 ? summary.path : c.name}
                </button>
              </span>
            ))}
            {view && <span className="muted small mono disk-crumb-size">{fileSize(view.map.size)}</span>}
          </nav>
          <div className="disk-grid">
            <Panel className="disk-map-panel">{view ? <Treemap view={view} mode={mode} onZoom={setFocus} onMenu={openMenu} /> : <div className="disk-map" />}</Panel>
            <Panel
              className="disk-tree-panel"
              title="Folders and files"
              right={
                <div className="disk-actions">
                  <button type="button" className="btn small" disabled={!sel} onClick={() => sel && reveal(sel)}>
                    <Icon name="folder" size={13} /> {finder}
                  </button>
                  <button type="button" className="btn small danger" disabled={!sel} onClick={() => sel && setConfirm(sel)}>
                    <Icon name="trash" size={13} /> Delete
                  </button>
                </div>
              }
            >
              {view && <TreeList scan={scanId} view={view} rev={rev} selected={sel?.id ?? null} onSelect={setSelected} onZoom={setFocus} onMenu={openMenu} />}
            </Panel>
          </div>
          {mode === "type" && (
            <div className="disk-legend">
              {KINDS.map((k) => (
                <span key={k.id} className="disk-legend-item small muted">
                  <span className="disk-swatch" style={{ background: k.color }} />
                  {k.label}
                </span>
              ))}
              <span className="disk-legend-item small muted">
                <span className="disk-swatch" style={{ background: FOLDER_COLOR }} />
                Folders too small to open up
              </span>
            </div>
          )}
        </>
      )}

      {tab === "files" && (
        <Panel title="Largest files" subtitle={`The ${largest?.length ?? 200} biggest files of the scan. Right-click a row for more.`}>
          {!largest ? (
            <p className="muted small">Sorting files...</p>
          ) : largest.length === 0 ? (
            <p className="muted small">No files here.</p>
          ) : (
            <div className="disk-files">
              {largest.map((f) => {
                const t: MenuTarget = { id: f.id, name: f.name, dir: false, size: f.size, path: f.path };
                const folder = f.path.slice(0, Math.max(0, f.path.length - f.name.length - 1));
                return (
                  <div
                    key={f.id}
                    className="disk-file"
                    onContextMenu={(e) => {
                      e.preventDefault();
                      openMenu(t, e.clientX, e.clientY);
                    }}
                  >
                    <span className="disk-swatch" style={{ background: kindOf(extOf(f.name)).color }} />
                    <span className="disk-file-text">
                      <span className="disk-label">{f.name}</span>
                      <span className="muted small mono disk-file-dir" title={f.path}>
                        {folder}
                      </span>
                    </span>
                    <span className="disk-size">
                      <span className="mono small">{fileSize(f.size)}</span>
                      <span className="disk-bar">
                        <span style={{ width: `${pct(f.size, largest[0].size)}%` }} />
                      </span>
                    </span>
                    <span className="disk-row-btns">
                      <button type="button" className="btn small ghost" onClick={() => reveal(t)} aria-label={mac ? `Show ${f.name} in Finder` : `Open ${f.name} in Explorer`} title={finder}>
                        <Icon name="folder" size={13} />
                      </button>
                      <button type="button" className="btn small ghost danger" onClick={() => setConfirm(t)} aria-label={`Delete ${f.name}`} title="Delete">
                        <Icon name="trash" size={13} />
                      </button>
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </Panel>
      )}

      {tab === "types" && (
        <Panel title="By type" subtitle="The space each file extension takes, and each kind of file above.">
          {!types ? (
            <p className="muted small">Counting file types...</p>
          ) : types.length === 0 ? (
            <p className="muted small">No files here.</p>
          ) : (
            <>
              <div className="disk-kinds" aria-hidden>
                {kindTotals.map((k) => (
                  <span key={k.kind.id} style={{ width: `${pct(k.bytes, totalTypes)}%`, background: k.kind.color }} title={`${k.kind.label}: ${fileSize(k.bytes)}`} />
                ))}
              </div>
              <div className="disk-legend">
                {kindTotals.map((k) => (
                  <span key={k.kind.id} className="disk-legend-item small muted">
                    <span className="disk-swatch" style={{ background: k.kind.color }} />
                    {k.kind.label} <span className="mono">{fileSize(k.bytes)}</span>
                  </span>
                ))}
              </div>
              <div className="disk-types">
                <div className="disk-types-head muted small">
                  <span>Extension</span>
                  <span>Kind</span>
                  <span>Files</span>
                  <span>Size</span>
                </div>
                {types.map((t) => {
                  const k = kindOf(t.ext);
                  return (
                    <div key={t.ext || "-"} className="disk-type">
                      <span className="disk-name">
                        <span className="disk-swatch" style={{ background: k.color }} />
                        <span className={t.ext ? "mono" : "muted"}>{t.ext ? `.${t.ext}` : "No extension"}</span>
                      </span>
                      <span className="muted small">{k.label}</span>
                      <span className="mono small muted">{t.files.toLocaleString("en-US")}</span>
                      <span className="disk-size">
                        <span className="mono small">{fileSize(t.bytes)}</span>
                        <span className="disk-bar">
                          <span style={{ width: `${pct(t.bytes, types[0].bytes)}%`, background: k.color }} />
                        </span>
                      </span>
                    </div>
                  );
                })}
              </div>
            </>
          )}
        </Panel>
      )}

      {menu && (
        <div className="disk-menu panel" style={{ left: menu.x, top: menu.y }} role="menu" onClick={(e) => e.stopPropagation()}>
          <div className="disk-menu-title small mono" title={menu.target.path}>
            {menu.target.name} <span className="muted">{fileSize(menu.target.size)}</span>
          </div>
          {menu.target.dir && (
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                setTab("folders");
                setFocus(menu.target.id);
                setMenu(null);
              }}
            >
              <Icon name="zoom" size={14} /> Zoom into this folder
            </button>
          )}
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              reveal(menu.target);
              setMenu(null);
            }}
          >
            <Icon name="folder" size={14} /> {finder}
          </button>
          {menu.target.id !== 0 && (
            <button
              type="button"
              role="menuitem"
              className="danger"
              onClick={() => {
                setConfirm(menu.target);
                setMenu(null);
              }}
            >
              <Icon name="trash" size={14} /> Delete
            </button>
          )}
        </div>
      )}

      {confirm && (
        <div className="disk-dialog-shade" onClick={() => !deleting && setConfirm(null)}>
          <div className="disk-dialog panel" role="alertdialog" aria-modal="true" aria-labelledby="disk-dialog-title" onClick={(e) => e.stopPropagation()}>
            <h2 id="disk-dialog-title">Send this {confirm.dir ? "folder" : "file"} to the {bin}?</h2>
            <p className="mono small disk-dialog-path">{confirm.path}</p>
            <p className="muted small">
              {fileSize(confirm.size)}
              {confirm.dir ? " with everything inside it" : ""}. You can put it back from the {bin}.{mac ? "" : " If it is too big for the bin, Windows asks you first before deleting it for good."}
            </p>
            <div className="disk-dialog-btns">
              <button type="button" className="btn ghost" disabled={deleting} onClick={() => setConfirm(null)} autoFocus>
                Cancel
              </button>
              <button type="button" className="btn danger" disabled={deleting} onClick={remove}>
                <Icon name="trash" size={14} /> {deleting ? "Moving..." : `Move to the ${bin}`}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
