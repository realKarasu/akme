// Run with: npm test (node --test, which strips the types itself).
import { test } from "node:test";
import assert from "node:assert/strict";
import type { HardwareReport } from "../src/types.ts";
import { DEMO_REPORT } from "../src/lib/hardware.ts";
import { boardTitle, cardMaker, configText, photoAsks, shortMaker } from "../src/lib/photos.ts";

const report = (): HardwareReport => ({
  ...DEMO_REPORT,
  cpu: { ...DEMO_REPORT.cpu, name: "AMD Ryzen 7 5700X 8-Core Processor" },
  board: { ...DEMO_REPORT.board, maker: "Gigabyte Technology Co., Ltd.", model: "B550 GAMING X V2" },
  memory: {
    totalMb: 32768,
    slots: 4,
    modules: [
      { slot: "DIMM 1", bank: null, sizeMb: 16384, kind: "DDR4", speedMts: 3600, configuredMts: 3592, maker: "G Skill Intl", partNumber: "F4-3600C16-16GVKC  " },
      { slot: "DIMM 2", bank: null, sizeMb: 16384, kind: "DDR4", speedMts: 3600, configuredMts: 3592, maker: "G Skill Intl", partNumber: "F4-3600C16-16GVKC" },
    ],
  },
  gpus: [{ ...DEMO_REPORT.gpus[0], name: "AMD Radeon RX 7900 XTX", vendorId: 0x1002, subsysId: 0x471e1da2 }],
});

test("maker names are shortened", () => {
  assert.equal(shortMaker("Gigabyte Technology Co., Ltd."), "Gigabyte");
  assert.equal(shortMaker("ASUSTeK COMPUTER INC."), "ASUS");
  assert.equal(shortMaker("Micro-Star International Co., Ltd."), "MSI");
  assert.equal(shortMaker("To Be Filled By O.E.M."), null);
  assert.equal(shortMaker("Example Boards Inc."), "Example Boards");
});

test("the card maker comes from the subsystem vendor", () => {
  assert.equal(cardMaker({ vendorId: 0x1002, subsysId: 0x471e1da2 }), "Sapphire");
  assert.equal(cardMaker({ vendorId: 0x10de, subsysId: 0x12345462 }), null);
  assert.equal(cardMaker({ vendorId: 0x10de, subsysId: 0x8a2210de }), null);
  assert.equal(cardMaker({ vendorId: 0x10de, subsysId: 0 }), null);
});

test("the configuration reads like a spec sheet", () => {
  const r = report();
  assert.equal(boardTitle(r), "Gigabyte B550 GAMING X V2");
  assert.equal(
    configText(r),
    "Motherboard: Gigabyte B550 GAMING X V2\nCPU: AMD Ryzen 7 5700X 8-Core Processor\nGPU: Sapphire AMD Radeon RX 7900 XTX\nRAM: 32 GB, 3,592 MT/s\n",
  );
  assert.ok(!configText(r).includes("—"));
});

test("photos are asked by names only", () => {
  const asks = photoAsks(report());
  assert.deepEqual(asks.board, { kind: "board", maker: "Gigabyte", model: "B550 GAMING X V2" });
  assert.deepEqual(asks.cpu, { kind: "cpu", maker: null, model: "AMD Ryzen 7 5700X 8-Core Processor" });
  assert.deepEqual(asks.gpus, [{ kind: "gpu", maker: "Sapphire", model: "AMD Radeon RX 7900 XTX" }]);
  assert.deepEqual(asks.ram, { kind: "ram", maker: "G Skill Intl", model: "F4-3600C16-16GVKC" });
  // Nothing but these three fields ever goes to the backend.
  for (const a of [asks.board, asks.cpu, asks.ram, ...asks.gpus]) assert.deepEqual(Object.keys(a!).sort(), ["kind", "maker", "model"]);
});

test("missing names ask for nothing", () => {
  const r = report();
  r.board = { ...r.board, model: null };
  r.memory = { ...r.memory, modules: [] };
  const asks = photoAsks(r);
  assert.equal(asks.board, null);
  assert.equal(asks.ram, null);
  assert.equal(boardTitle(r), null);
});
