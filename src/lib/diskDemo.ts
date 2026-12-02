// A made-up drive for the Disk space page in a plain browser. It answers like the Rust side:
// one scan at a time, ids that belong to it, a folder's children largest first, a pruned map.
import type { DiskChildren, DiskCrumb, DiskDeleteResult, DiskDrive, DiskFile, DiskMapNode, DiskMapView, DiskNode, DiskProgress, DiskSummary, DiskType } from "../types";

interface FakeNode {
  id: number;
  name: string;
  parent: number;
  dir: boolean;
  size: number;
  files: number;
  kids: number[];
  gone: boolean;
}

const GB = 1024 ** 3;
const MB = 1024 ** 2;

const DRIVES: DiskDrive[] = [
  { path: "C:\\", label: "Windows", fs: "NTFS", removable: false, total: 1000 * GB, free: 312 * GB },
  { path: "D:\\", label: "Games", fs: "NTFS", removable: false, total: 2000 * GB, free: 1210 * GB },
  { path: "E:\\", label: "USB", fs: "exFAT", removable: true, total: 64 * GB, free: 41 * GB },
];

// A small seeded random so the demo looks the same on every reload.
function rng(seed: number) {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
}

const EXTS = ["dll", "exe", "png", "jpg", "mp4", "json", "pak", "log", "txt", "js", "ttf", "wav", "zip", "dat", "cache"];
const WORDS = ["Assets", "Cache", "Data", "Logs", "Media", "Packages", "Saves", "Shaders", "Plugins", "Textures", "Audio", "Temp", "Backups", "Builds", "Downloads"];

let nodes: FakeNode[] = [];
let deniedId = -1;
let scanId = 0;
let rootPath = "";
let busy = false;
let cancelled = false;

function add(parent: number, name: string, dir: boolean, size = 0): number {
  const id = nodes.length;
  nodes.push({ id, name, parent, dir, size, files: dir ? 0 : 1, kids: [], gone: false });
  if (parent >= 0) nodes[parent].kids.push(id);
  return id;
}

function fill(parent: number, depth: number, rand: () => number, weight: number) {
  const fileCount = 3 + Math.floor(rand() * 9);
  for (let i = 0; i < fileCount; i++) {
    const ext = EXTS[Math.floor(rand() * EXTS.length)];
    const size = Math.floor(rand() ** 3 * weight * 300 * MB) + 1024;
    add(parent, `${ext === "dll" ? "lib" : "file"}${i + 1}.${ext}`, false, size);
  }
  if (depth <= 0) return;
  const dirCount = 2 + Math.floor(rand() * 4);
  for (let i = 0; i < dirCount; i++) {
    const d = add(parent, WORDS[Math.floor(rand() * WORDS.length)] + (i ? ` ${i + 1}` : ""), true);
    fill(d, depth - 1, rand, weight * (0.3 + rand()));
  }
}

function build(path: string) {
  nodes = [];
  const rand = rng(path.length * 7919 + path.charCodeAt(0));
  const root = add(-1, path, true);
  const top: [string, number][] = [
    ["Windows", 1.4],
    ["Program Files", 1.8],
    ["Program Files (x86)", 0.9],
    ["Users", 2.6],
    ["Games", 3.2],
    ["ProgramData", 0.6],
  ];
  for (const [name, w] of top) fill(add(root, name, true), 3, rand, w);
  add(root, "pagefile.sys", false, 16 * GB);
  add(root, "hiberfil.sys", false, 6.4 * GB);
  // A folder Akmē could not open: it stays empty.
  deniedId = add(root, "System Volume Information", true);
  // Sizes from the leaves up: children always have larger ids.
  for (let i = nodes.length - 1; i > 0; i--) {
    const n = nodes[i];
    nodes[n.parent].size += n.size;
    nodes[n.parent].files += n.files;
  }
}

const live = (id: number) => id >= 0 && id < nodes.length && !nodes[id].gone;

function info(id: number): DiskNode {
  const n = nodes[id];
  const kids = n.kids.filter((k) => !nodes[k].gone);
  return { id, name: n.name, size: n.size, files: n.files, dir: n.dir, hasChildren: kids.length > 0, denied: id === deniedId, link: false };
}

function sorted(id: number): number[] {
  return nodes[id].kids.filter((k) => !nodes[k].gone).sort((a, b) => nodes[b].size - nodes[a].size || nodes[a].name.localeCompare(nodes[b].name));
}

function path(id: number): string {
  const parts: string[] = [];
  for (let i = id; i > 0; i = nodes[i].parent) parts.unshift(nodes[i].name);
  return rootPath.replace(/\\$/, "") + "\\" + parts.join("\\");
}

function trail(id: number): DiskCrumb[] {
  const out: DiskCrumb[] = [];
  for (let i = id; i >= 0; i = nodes[i].parent) out.unshift({ id: i, name: nodes[i].name });
  return out;
}

function map(id: number, depth: number, min: number): DiskMapNode {
  const n = nodes[id];
  const children = depth > 0 ? sorted(id).filter((k) => nodes[k].size >= min && nodes[k].size > 0).slice(0, 150).map((k) => map(k, depth - 1, min)) : [];
  return { id, name: n.name, size: n.size, dir: n.dir, children };
}

function check(scan: number, id: number) {
  if (scan !== scanId || nodes.length === 0) throw "This scan is no longer in memory. Scan again.";
  if (!live(id)) throw "This item is no longer there.";
}

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

function extOf(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
}

export const diskDemo = {
  async drives(): Promise<DiskDrive[]> {
    return DRIVES;
  },

  async pickFolder(): Promise<string | null> {
    return "C:\\Users\\Demo\\Projects";
  },

  async scan(target: string): Promise<DiskSummary> {
    if (busy) throw "A scan is already running.";
    busy = true;
    cancelled = false;
    nodes = [];
    try {
      build(target);
      rootPath = target;
      const total = nodes[0].size;
      const files = nodes[0].files;
      const folders = nodes.filter((n) => n.dir).length;
      const steps = 14;
      for (let i = 1; i <= steps; i++) {
        await wait(110);
        if (cancelled) {
          nodes = [];
          throw "Scan stopped.";
        }
        const f = i / steps;
        const some = nodes[Math.floor(f * (nodes.length - 1))];
        const detail: DiskProgress = {
          files: Math.round(files * f),
          folders: Math.round(folders * f),
          bytes: Math.round(total * f),
          current: path(some.dir ? some.id : some.parent),
          seconds: i * 0.11,
        };
        window.dispatchEvent(new CustomEvent("akme:disk-progress", { detail }));
      }
      scanId++;
      return { scan: scanId, path: target, root: info(0), folders, denied: 1, seconds: steps * 0.11, admin: false };
    } finally {
      busy = false;
    }
  },

  async cancel(): Promise<void> {
    cancelled = true;
  },

  async children(scan: number, id: number): Promise<DiskChildren> {
    check(scan, id);
    const all = sorted(id);
    const items = all.slice(0, 500);
    const rest = all.slice(500);
    return { items: items.map(info), more: rest.length, moreBytes: rest.reduce((a, k) => a + nodes[k].size, 0) };
  },

  async map(scan: number, id: number): Promise<DiskMapView> {
    check(scan, id);
    return { path: path(id), trail: trail(id), map: map(id, 3, nodes[id].size / 4000) };
  },

  async largest(scan: number): Promise<DiskFile[]> {
    check(scan, 0);
    return nodes
      .filter((n) => !n.dir && !n.gone && n.size > 0)
      .sort((a, b) => b.size - a.size)
      .slice(0, 200)
      .map((n) => ({ id: n.id, name: n.name, path: path(n.id), size: n.size }));
  },

  async types(scan: number): Promise<DiskType[]> {
    check(scan, 0);
    const by = new Map<string, DiskType>();
    for (const n of nodes) {
      if (n.dir || n.gone) continue;
      const ext = extOf(n.name);
      const t = by.get(ext) ?? { ext, bytes: 0, files: 0 };
      t.bytes += n.size;
      t.files += 1;
      by.set(ext, t);
    }
    return [...by.values()].sort((a, b) => b.bytes - a.bytes).slice(0, 150);
  },

  async reveal(scan: number, id: number): Promise<void> {
    check(scan, id);
  },

  async remove(scan: number, id: number): Promise<DiskDeleteResult> {
    check(scan, id);
    if (id === 0) throw "Akmē does not delete the folder you scanned.";
    const n = nodes[id];
    const stack = [id];
    while (stack.length) {
      const k = stack.pop()!;
      nodes[k].gone = true;
      stack.push(...nodes[k].kids);
    }
    for (let up = n.parent; up >= 0; up = nodes[up].parent) {
      nodes[up].size -= n.size;
      nodes[up].files -= n.files;
    }
    return { freed: n.size, root: info(0) };
  },
};
