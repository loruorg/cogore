import type { LevelSpec, PartGauge, PartSpec } from "@cogore/schema";
import { expect, it } from "vitest";
import cache from "../../../content/catalog/parts/cache.redis.json";
import client from "../../../content/catalog/parts/client.web.json";
import database from "../../../content/catalog/parts/db.postgres.json";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import level from "../../../content/levels/signal/signal-01.json";
import prices from "../../../content/prices/2026-10.json";
import { createDocument } from "../doc/document";
import { BoardModel } from "../model/board";
import { partCapacity } from "../model/capacity";
import { liveLabels, sameLabels } from "./live";
import { boardNumber, scenePrimitives, zoneHeader } from "./scene";
import { cssBoardColors } from "./svg";

const spec = level as unknown as LevelSpec;
const catalog = new Map(
  [client, api, database, cache].map((part) => [part.id, part as unknown as PartSpec]),
);
function setup() {
  return new BoardModel(createDocument(spec.given), catalog, spec);
}
const texts = (model: BoardModel, options: Partial<Parameters<typeof scenePrimitives>[1]> = {}) =>
  scenePrimitives(model, { colors: cssBoardColors, zoom: 1, ...options }).flatMap((item) =>
    item.kind === "text" ? [item.text] : [],
  );

it("shows the send rate of a client, the size of each part and the host price from data", () => {
  const model = setup();
  expect(model.sendRate("users")).toBe(2000);
  expect(model.sendRate("api")).toBeUndefined();
  const shown = texts(model, { prices: prices.items });
  expect(shown).toContain("2,000 req/s");
  expect(shown).toContain("1 vCPU · 1 GB");
  expect(shown).toContain("0.5 vCPU · 2 GB");
  // The host shows its kind and size from its props, and its price from the price table.
  expect(shown).toContain("VPS · 2 vCPU · 8 GB");
  expect(shown).toContain("16 USD/mo");
  expect(shown.join(" ")).not.toMatch(/replica/);
  // Copies of a part show as a count after its size.
  const free = new BoardModel(createDocument(), catalog);
  const copy = free.addPart(api.id, { x: 0, y: 0 });
  free.setProperty([copy], "replicas", 3);
  expect(texts(free)).toContain("1 vCPU · 1 GB × 3");
  free.destroy();
  // Without prices the host shows its size only.
  expect(texts(model)).not.toContain("16 USD/mo");
  const zone = model.scene.nodes.get("box-a");
  if (!zone) throw new Error("Missing host");
  expect(zoneHeader(model, zone, { prices: prices.items })).toEqual({
    left: "VPS · 2 vCPU · 8 GB",
    right: "16 USD/mo",
  });
  expect(zoneHeader(model, zone, { zoneDetail: () => "Box A" }).left).toBe("Box A");
  model.destroy();
  // A tall zone (the phone layout) keeps its text in the left half, where no link enters.
  const tall = new BoardModel(
    createDocument({
      ...spec.given,
      zones: spec.given.zones.map((item) => ({ ...item, w: 240, h: 400 })),
    }),
    catalog,
    spec,
  );
  const tallText = texts(tall, { prices: prices.items });
  expect(tallText).toContain("VPS");
  expect(tallText).not.toContain("VPS · 2 vCPU · 8 GB");
  expect(tallText).toContain("16 USD/mo");
  tall.destroy();
});

it("turns measured link rates into board text: sends, reads against capacity, and loads", () => {
  const model = setup();
  const db = model.scene.nodes.get("db"),
    apiNode = model.scene.nodes.get("api");
  expect(partCapacity(catalog.get(database.id), db?.props ?? {}, 0.95)).toEqual({
    rate: 1000,
    unit: "reads",
  });
  expect(partCapacity(catalog.get(database.id), db?.props ?? {}, 0.2)).toEqual({
    rate: 1250,
    unit: "writes",
  });
  expect(partCapacity(catalog.get(api.id), apiNode?.props ?? {})?.rate).toBeCloseTo(3333.33, 1);
  expect(partCapacity(catalog.get(client.id), {})).toBeNull();
  const gauges = new Map<string, PartGauge>([
    ["api", { cpu: 153, ram: 0, disk: 0, queue: 0, err: 0, state: "busy" }],
    ["db", { cpu: 255, ram: 0, disk: 0, queue: 40, err: 0, state: "saturated" }],
  ]);
  const live = liveLabels(
    model,
    new Map([
      ["users-api", { rate: 2003, reads: 1903 }],
      ["api-db", { rate: 2003, reads: 1903 }],
    ]),
    gauges,
  );
  expect(live.links.get("api-db")).toBe("2,000/s");
  expect(live.parts.get("users")).toEqual({ detail: "2,000 req/s" });
  expect(live.parts.get("api")?.detail).toBe("2,000 / 3,300 req/s");
  expect(live.parts.get("api")?.load).toBeCloseTo(0.601, 3);
  expect(live.parts.get("db")?.detail).toBe("1,900 / 1,000 reads/s");
  expect(live.parts.get("db")?.load).toBeCloseTo(1.903, 3);
  const shown = texts(model, { live });
  // The full line, or the short line when the package is too narrow for it.
  expect(shown.some((text) => text.startsWith("1,900 / 1,000"))).toBe(true);
  expect(shown).toContain("190%");
  expect(shown).toContain(" · 2,000/s");
  expect(shown).toContain("60%");
  // Small changes in the rate keep the same text, so the scene is not rebuilt.
  const again = liveLabels(
    model,
    new Map([
      ["users-api", { rate: 1998, reads: 1899 }],
      ["api-db", { rate: 1998, reads: 1899 }],
    ]),
    gauges,
  );
  expect(sameLabels(live, again)).toBe(true);
  model.destroy();
});

it("shows the hit share of a cache from the reads it passes on", () => {
  const model = setup();
  const id = model.addPart(cache.id, { x: 400, y: 300 });
  const into = model.connect("api", id);
  const out = model.connect(id, "db");
  const live = liveLabels(
    model,
    new Map([
      [into, { rate: 2000, reads: 1900 }],
      [out, { rate: 240, reads: 140 }],
    ]),
  );
  expect(live.parts.get(id)?.detail).toBe("2,000 req/s · 93% hits");
  expect(live.parts.get(id)?.short).toBe("2,000 req/s");
  expect(live.parts.get("db")?.detail).toBe("140 / 1,000 reads/s");
  model.destroy();
});

it("rounds board numbers to two significant digits for rates", () => {
  expect(boardNumber(1903, true)).toBe("1,900");
  expect(boardNumber(12_345, true)).toBe("12,000");
  expect(boardNumber(95.4, true)).toBe("95");
  expect(boardNumber(0.25)).toBe("0.25");
  expect(boardNumber(2.34, true)).toBe("2.3");
  expect(boardNumber(0.5)).toBe("0.5");
  expect(boardNumber(16)).toBe("16");
});
