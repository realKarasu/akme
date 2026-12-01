import type { CursorDesign, CursorImage, CursorRole, CursorSettings } from "../types";

// The pointer shapes Luna draws. Everything is laid out in a 32 by 32 box and scaled to the
// size asked for, so one description gives every pixel size Windows may want.

export const CURSOR_ROLES: { role: string; label: string }[] = [
  { role: "Arrow", label: "Arrow" },
  { role: "Hand", label: "Link" },
  { role: "IBeam", label: "Text" },
  { role: "Crosshair", label: "Precision" },
  { role: "SizeWE", label: "Resize sideways" },
  { role: "SizeNS", label: "Resize up and down" },
  { role: "SizeNWSE", label: "Resize corner" },
  { role: "SizeNESW", label: "Resize other corner" },
  { role: "SizeAll", label: "Move" },
  { role: "No", label: "Not allowed" },
];

/** The pixel sizes written in each pointer file. Windows picks the closest one. */
export const CURSOR_SIZES = [32, 48, 64, 96, 128];

interface Part {
  path: Path2D;
  /** A closed shape that is filled, or a line of this width. */
  line?: number;
}

interface Look {
  /** Outline width. */
  edge: number;
  /** How far filled shapes are rounded outwards. */
  soft: number;
  round: boolean;
}

const LOOKS: Record<CursorDesign, Look> = {
  classic: { edge: 1.3, soft: 0, round: false },
  sharp: { edge: 1.1, soft: 0, round: false },
  round: { edge: 1.5, soft: 1.2, round: true },
  dot: { edge: 1.5, soft: 0.8, round: true },
};

const poly = (points: number[][]) => {
  const p = new Path2D();
  points.forEach(([x, y], i) => (i ? p.lineTo(x, y) : p.moveTo(x, y)));
  p.closePath();
  return p;
};

const lines = (segments: number[][]) => {
  const p = new Path2D();
  for (const [x1, y1, x2, y2] of segments) {
    p.moveTo(x1, y1);
    p.lineTo(x2, y2);
  }
  return p;
};

const circle = (x: number, y: number, r: number) => {
  const p = new Path2D();
  p.arc(x, y, r, 0, Math.PI * 2);
  return p;
};

const turned = (path: Path2D, degrees: number) => {
  const p = new Path2D();
  p.addPath(path, new DOMMatrix().translate(16, 16).rotate(degrees).translate(-16, -16));
  return p;
};

// A two headed arrow lying flat, centred in the box.
const DOUBLE = [
  [3, 16],
  [9.5, 9.5],
  [9.5, 14],
  [22.5, 14],
  [22.5, 9.5],
  [29, 16],
  [22.5, 22.5],
  [22.5, 18],
  [9.5, 18],
  [9.5, 22.5],
];
// The same, thinner, for the four way move pointer.
const DOUBLE_THIN = [
  [2.5, 16],
  [8, 11],
  [8, 14.6],
  [24, 14.6],
  [24, 11],
  [29.5, 16],
  [24, 21],
  [24, 17.4],
  [8, 17.4],
  [8, 21],
];

/** The parts of one pointer and its hot spot, in the 32 box. */
function shape(role: string, design: CursorDesign): { parts: Part[]; hot: [number, number] } {
  const centre: [number, number] = [16, 16];
  switch (role) {
    case "Arrow":
      if (design === "dot") return { parts: [{ path: circle(16, 16, 5.5) }], hot: centre };
      if (design === "sharp")
        return {
          parts: [{ path: poly([[3, 2], [10.5, 25.5], [13.9, 15.9], [23.5, 12.5]]) }],
          hot: [3, 2],
        };
      if (design === "round")
        return {
          parts: [{ path: poly([[4.5, 3.5], [4.5, 22.5], [9.3, 18.3], [12.6, 25.8], [15, 24.8], [11.8, 17.4], [18, 17.4]]) }],
          hot: [3, 2],
        };
      return {
        parts: [{ path: poly([[3, 2], [3, 24.5], [8.6, 19.4], [12.3, 27.8], [15.8, 26.3], [12.1, 18], [19.8, 18]]) }],
        hot: [3, 2],
      };
    case "Hand":
      if (design === "dot") return { parts: [{ path: circle(16, 16, 8), line: 2.4 }, { path: circle(16, 16, 2.2) }], hot: centre };
      return {
        parts: [
          {
            path: poly([[10.5, 4.5], [14.5, 4.5], [14.5, 13], [18.2, 13.6], [21.4, 14.4], [24.5, 15.6], [24.5, 22], [21.5, 29], [11.5, 29], [5.5, 20.5], [7.6, 18.4], [10.5, 21]]),
          },
        ],
        hot: [12, 3],
      };
    case "IBeam":
      return {
        parts: [{ path: lines([[16, 5, 16, 27], [12.5, 5, 19.5, 5], [12.5, 27, 19.5, 27]]), line: 1.6 }],
        hot: centre,
      };
    case "Crosshair":
      return {
        parts: [{ path: lines([[16, 3.5, 16, 12.5], [16, 19.5, 16, 28.5], [3.5, 16, 12.5, 16], [19.5, 16, 28.5, 16]]), line: 1.8 }, { path: circle(16, 16, 1) }],
        hot: centre,
      };
    case "SizeWE":
      return { parts: [{ path: poly(DOUBLE) }], hot: centre };
    case "SizeNS":
      return { parts: [{ path: turned(poly(DOUBLE), 90) }], hot: centre };
    case "SizeNWSE":
      return { parts: [{ path: turned(poly(DOUBLE), 45) }], hot: centre };
    case "SizeNESW":
      return { parts: [{ path: turned(poly(DOUBLE), -45) }], hot: centre };
    case "SizeAll":
      return { parts: [{ path: poly(DOUBLE_THIN) }, { path: turned(poly(DOUBLE_THIN), 90) }], hot: centre };
    default:
      return { parts: [{ path: circle(16, 16, 10), line: 3 }, { path: lines([[9.2, 9.2, 22.8, 22.8]]), line: 3 }], hot: centre };
  }
}

// The shapes above fill the 32 box, but the pointer Windows ships only uses about two thirds of
// it (its arrow is 19 pixels tall). Drawing at this scale makes 32 px match Windows size 1.
const FIT = 0.72;

const hex = (v: string, fallback: string) => (/^#[0-9a-f]{6}$/i.test(v) ? v : fallback);

/** Draws one pointer on a canvas context, filling a square of `size` pixels from its origin. */
export function drawCursor(ctx: CanvasRenderingContext2D, role: string, look: CursorSettings, size: number): [number, number] {
  const style = LOOKS[look.design] ?? LOOKS.classic;
  const { parts, hot } = shape(role, look.design);
  const fill = hex(look.color, "#ffffff");
  const edge = hex(look.outline, "#101216");
  ctx.save();
  ctx.scale(size / 32, size / 32);
  // Shrink around the hot spot, so the pixel that clicks stays where it is.
  ctx.translate(hot[0], hot[1]);
  ctx.scale(FIT, FIT);
  ctx.translate(-hot[0], -hot[1]);
  ctx.lineJoin = style.round ? "round" : "miter";
  ctx.lineCap = style.round ? "round" : "square";
  ctx.miterLimit = 6;
  // The outline of every part first, so parts that overlap join into one shape.
  ctx.strokeStyle = edge;
  for (const p of parts) {
    ctx.lineWidth = p.line ? p.line + style.edge * 2 : (style.soft + style.edge) * 2;
    ctx.stroke(p.path);
  }
  ctx.strokeStyle = fill;
  ctx.fillStyle = fill;
  for (const p of parts) {
    if (p.line) {
      ctx.lineWidth = p.line;
      ctx.stroke(p.path);
    } else {
      if (style.soft > 0) {
        ctx.lineWidth = style.soft * 2;
        ctx.stroke(p.path);
      }
      ctx.fill(p.path);
    }
  }
  ctx.restore();
  return hot;
}

function base64(bytes: Uint8ClampedArray): string {
  let out = "";
  for (let i = 0; i < bytes.length; i += 0x8000) out += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(out);
}

/** Every pointer, at every size, ready for cursor_apply. */
export function renderCursors(look: CursorSettings): CursorRole[] {
  const canvas = document.createElement("canvas");
  return CURSOR_ROLES.map(({ role }) => {
    const images: CursorImage[] = CURSOR_SIZES.map((size) => {
      canvas.width = size;
      canvas.height = size;
      const ctx = canvas.getContext("2d", { willReadFrequently: true })!;
      ctx.clearRect(0, 0, size, size);
      const [hx, hy] = drawCursor(ctx, role, look, size);
      const spot = (v: number) => Math.min(size - 1, Math.max(0, Math.round((v * size) / 32)));
      return { size, hotX: spot(hx), hotY: spot(hy), rgba: base64(ctx.getImageData(0, 0, size, size).data) };
    });
    return { role, images };
  });
}
