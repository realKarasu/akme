// Run with: npm test (node --test, which strips the types itself).
import { test } from "node:test";
import assert from "node:assert/strict";
import { squarify, type Rect } from "../src/lib/squarify.ts";

const area = (r: Rect) => r.w * r.h;
const near = (a: number, b: number, eps = 1e-6) => Math.abs(a - b) <= eps * Math.max(1, Math.abs(b));

function overlap(a: Rect, b: Rect): number {
  const w = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x);
  const h = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
  return w > 0 && h > 0 ? w * h : 0;
}

test("areas follow the values and fill the rectangle", () => {
  const values = [6, 6, 4, 3, 2, 2, 1];
  const rect = { x: 0, y: 0, w: 600, h: 400 };
  const out = squarify(values, (v) => v, rect);
  assert.equal(out.length, values.length);
  const total = values.reduce((a, b) => a + b, 0);
  for (const p of out) assert.ok(near(area(p.rect), (p.item / total) * 600 * 400, 1e-9));
  assert.ok(near(out.reduce((a, p) => a + area(p.rect), 0), 600 * 400));
});

test("boxes stay inside and never overlap", () => {
  const values = Array.from({ length: 60 }, (_, i) => ((i * 7919) % 97) + 1);
  const rect = { x: 10, y: 20, w: 333, h: 211 };
  const out = squarify(values, (v) => v, rect);
  for (const p of out) {
    assert.ok(p.rect.x >= rect.x - 1e-9 && p.rect.y >= rect.y - 1e-9);
    assert.ok(p.rect.x + p.rect.w <= rect.x + rect.w + 1e-6);
    assert.ok(p.rect.y + p.rect.h <= rect.y + rect.h + 1e-6);
  }
  for (let i = 0; i < out.length; i++)
    for (let j = i + 1; j < out.length; j++) assert.ok(overlap(out[i].rect, out[j].rect) < 1e-6, `boxes ${i} and ${j} overlap`);
});

test("equal items come out close to squares", () => {
  const out = squarify([1, 1, 1, 1], (v) => v, { x: 0, y: 0, w: 100, h: 100 });
  for (const p of out) {
    assert.ok(near(p.rect.w, 50) && near(p.rect.h, 50), JSON.stringify(p.rect));
  }
});

test("largest first, and empty or zero items are skipped", () => {
  const items = [{ v: 1 }, { v: 0 }, { v: 5 }, { v: -2 }, { v: 3 }];
  const out = squarify(items, (i) => i.v, { x: 0, y: 0, w: 50, h: 30 });
  assert.deepEqual(
    out.map((p) => p.item.v),
    [5, 3, 1],
  );
  assert.deepEqual(squarify([], (v: number) => v, { x: 0, y: 0, w: 10, h: 10 }), []);
  assert.deepEqual(squarify([1], (v) => v, { x: 0, y: 0, w: 0, h: 10 }), []);
});

test("a larger total leaves the rest of the rectangle empty", () => {
  const out = squarify([2, 2], (v) => v, { x: 0, y: 0, w: 100, h: 100 }, 8);
  const used = out.reduce((a, p) => a + area(p.rect), 0);
  assert.ok(near(used, 5000));
});
