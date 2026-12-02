// The squarified treemap layout (Bruls, Huizing and van Wijk): items are laid in rows along the
// shorter side of the space left, and a row grows only while that keeps its boxes closer to
// squares. Pure and free of the DOM so it can be tested with node --test.

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Placed<T> {
  item: T;
  rect: Rect;
}

/** The worst aspect ratio of a row of `areas` laid along a side of length `side`. */
function worst(areas: number[], sum: number, side: number): number {
  if (areas.length === 0 || sum <= 0) return Infinity;
  let max = 0;
  let min = Infinity;
  for (const a of areas) {
    if (a > max) max = a;
    if (a < min) min = a;
  }
  const s2 = sum * sum;
  const side2 = side * side;
  return Math.max((side2 * max) / s2, s2 / (side2 * min));
}

/**
 * Lays `items` out in `rect`, each with an area in proportion to `value(item)`. Items with no
 * positive value are left out. `total` may be larger than the sum of the values: the rest of
 * the rectangle then stays empty, at the end of the layout.
 */
export function squarify<T>(items: T[], value: (item: T) => number, rect: Rect, total?: number): Placed<T>[] {
  const list = items.map((item) => ({ item, v: value(item) })).filter((e) => e.v > 0 && Number.isFinite(e.v));
  list.sort((a, b) => b.v - a.v);
  const sum = list.reduce((acc, e) => acc + e.v, 0);
  const whole = Math.max(sum, total ?? 0);
  const out: Placed<T>[] = [];
  if (list.length === 0 || rect.w <= 0 || rect.h <= 0 || whole <= 0) return out;

  const scale = (rect.w * rect.h) / whole;
  const areas = list.map((e) => e.v * scale);
  let { x, y, w, h } = rect;
  let i = 0;

  while (i < list.length) {
    const side = Math.min(w, h);
    if (side <= 0) break;
    const row: number[] = [areas[i]];
    let rowSum = areas[i];
    let j = i + 1;
    while (j < list.length) {
      const next = rowSum + areas[j];
      if (worst([...row, areas[j]], next, side) > worst(row, rowSum, side)) break;
      row.push(areas[j]);
      rowSum = next;
      j++;
    }

    if (w >= h) {
      // A column on the left, as wide as its area needs over the full height.
      const colW = Math.min(w, rowSum / h);
      let cy = y;
      for (let k = 0; k < row.length; k++) {
        const ih = k === row.length - 1 ? y + h - cy : row[k] / colW;
        out.push({ item: list[i + k].item, rect: { x, y: cy, w: colW, h: ih } });
        cy += ih;
      }
      x += colW;
      w -= colW;
    } else {
      // A row at the top, as tall as its area needs over the full width.
      const rowH = Math.min(h, rowSum / w);
      let cx = x;
      for (let k = 0; k < row.length; k++) {
        const iw = k === row.length - 1 ? x + w - cx : row[k] / rowH;
        out.push({ item: list[i + k].item, rect: { x: cx, y, w: iw, h: rowH } });
        cx += iw;
      }
      y += rowH;
      h -= rowH;
    }
    i = j;
  }
  return out;
}
