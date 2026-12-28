import { test } from "node:test";
import assert from "node:assert/strict";
import { entries, menus, pageShown, parentMenu } from "../src/lib/nav.ts";

test("each tool has one destination and direct shortcuts stay outside menus", () => {
  assert.equal(new Set(entries.map((item) => item.page)).size, entries.length);
  assert.equal(menus.length, 8);
  for (const id of ["crosshair", "zoom", "autoclicker", "settings", "binds"] as const) {
    assert.ok(entries.some((entry) => entry.page === id));
    assert.equal(parentMenu(id), undefined);
  }
  assert.equal(parentMenu("servers")?.id, "discord");
  assert.equal(parentMenu("calibration")?.id, "display");
  assert.equal(parentMenu("perf")?.id, "diagnostics");
  assert.equal(parentMenu("shredder")?.id, "storage");
});

test("navigation respects platform support and optimizer availability", () => {
  const linux = { platform: "linux", optimizer: false };
  const mac = { ...linux, platform: "macos" };
  const windows = { platform: "windows", optimizer: true };
  assert.ok(entries.every(({ page }) => pageShown(page, windows)));
  assert.equal(pageShown("optimizer", { ...windows, optimizer: false }), false);
  assert.equal(pageShown("servers", mac), false);
  assert.equal(pageShown("calibration", linux), true);
  assert.deepEqual(entries.filter(({ page }) => pageShown(page, mac) && !pageShown(page, linux))
    .map(({ page }) => page), ["disk", "clean"]);
});
