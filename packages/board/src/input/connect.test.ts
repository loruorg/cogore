import type { PartSpec } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import cache from "../../../content/catalog/parts/cache.redis.json";
import client from "../../../content/catalog/parts/client.web.json";
import db from "../../../content/catalog/parts/db.postgres.json";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import { createDocument, simulationSnapshot } from "../doc/document";
import { BoardModel, type LinkDrag } from "../model/board";
import {
  handlePoint,
  hoverAt,
  linkGesture,
  linkTargets,
  padColumn,
  portAt,
  traceAt,
} from "./connect";

const catalog = new Map([api, cache, client, db].map((part) => [part.id, part as PartSpec]));
/** Users at 0, API at 400, Postgres at 800 on one row; a cache below the API. */
function fixture() {
  const model = new BoardModel(createDocument(), catalog);
  const users = model.addPart(client.id, { x: 0, y: 0 });
  const service = model.addPart(api.id, { x: 400, y: 0 });
  const store = model.addPart(db.id, { x: 800, y: 0 });
  const memory = model.addPart(cache.id, { x: 400, y: 240 });
  const link = model.connect(users, service);
  model.scene.routes.set(link, [
    { x: 144, y: 40 },
    { x: 400, y: 40 },
  ]);
  model.select([]);
  return { model, users, service, store, memory, link };
}
const none = () => false;

describe("pad columns and handles", () => {
  it("finds the left and right pad columns and keeps the body for a move", () => {
    const { model, service } = fixture();
    expect(portAt(model, { x: 405, y: 44 }, "mouse")).toEqual({ id: service, side: "left" });
    expect(portAt(model, { x: 540, y: 44 }, "mouse")).toEqual({ id: service, side: "right" });
    expect(portAt(model, { x: 472, y: 44 }, "mouse")).toBeNull();
    // A thin band outside the edge counts for a mouse, not for a finger.
    expect(portAt(model, { x: 394, y: 44 }, "mouse")).toEqual({ id: service, side: "left" });
    expect(portAt(model, { x: 394, y: 44 }, "touch")).toBeNull();
    // Touch columns are wider.
    expect(portAt(model, { x: 420, y: 44 }, "mouse")).toBeNull();
    expect(portAt(model, { x: 420, y: 44 }, "touch")).toEqual({ id: service, side: "left" });
    // Above and below the package is not a pad column.
    expect(portAt(model, { x: 405, y: -4 }, "mouse")).toBeNull();
  });

  it("keeps the columns in screen pixels and leaves a body on small packages", () => {
    const { model, service } = fixture();
    const node = model.scene.nodes.get(service);
    if (!node) throw new Error("Missing part.");
    expect(padColumn(node, 1, "mouse")).toBe(16);
    expect(padColumn(node, 2, "mouse")).toBe(8);
    // 144 world units at zoom 0.25 are 36 px: each column is 6 px, the body keeps 24 px.
    expect(padColumn(node, 0.25, "mouse") * 0.25).toBe(6);
    expect(padColumn(node, 0.25, "touch")).toBe(0);
    model.camera.value = { x: 0, y: 0, zoom: 0.25 };
    expect(portAt(model, { x: 400 + 72, y: 44 }, "touch")).toBeNull();
  });

  it("hits a shown handle with a generous touch target", () => {
    const { model, service } = fixture();
    const node = model.scene.nodes.get(service);
    if (!node) throw new Error("Missing part.");
    const center = handlePoint(node, "right", 1);
    expect(center).toEqual({ x: 560, y: 44 });
    const shown = (id: string) => id === service;
    expect(portAt(model, { x: 560, y: 64 }, "touch", shown)).toEqual({
      id: service,
      side: "right",
    });
    expect(portAt(model, { x: 560, y: 64 }, "mouse", shown)).toBeNull();
    expect(portAt(model, { x: 560, y: 64 }, "touch", none)).toBeNull();
    // The Users trace lands on the left side at y 48, so that handle moves to the upper quarter.
    expect(handlePoint(node, "left", 1, model.scene)).toEqual({ x: 384, y: 22 });
    expect(handlePoint(node, "right", 1, model.scene)).toEqual(center);
    expect(portAt(model, { x: 384, y: 24 }, "mouse", shown)).toEqual({ id: service, side: "left" });
  });

  it("reads hover as a pad column, a part, a trace or nothing", () => {
    const { model, service, link } = fixture();
    expect(hoverAt(model, { x: 540, y: 44 }, "mouse", true)).toEqual({
      kind: "port",
      id: service,
      side: "right",
    });
    expect(hoverAt(model, { x: 540, y: 44 }, "mouse", false)).toEqual({
      kind: "part",
      id: service,
    });
    expect(hoverAt(model, { x: 270, y: 43 }, "mouse", true)).toEqual({ kind: "trace", id: link });
    expect(traceAt(model, { x: 270, y: 50 }, "mouse")).toBeNull();
    expect(traceAt(model, { x: 270, y: 58 }, "touch")).toBe(link);
    expect(hoverAt(model, { x: 270, y: 200 }, "mouse", true)).toBeNull();
  });
});

describe("link targets", () => {
  it("uses the drag direction first and the reverse link when only it is valid", () => {
    const { model, users, service, store, memory } = fixture();
    const fromService = linkTargets(model, service);
    expect(fromService.get(store)).toEqual({ from: service, to: store });
    expect(fromService.get(memory)).toEqual({ from: service, to: memory });
    // Users already sends to the API. A second parallel link is not offered.
    expect(fromService.has(users)).toBe(false);
    // A drag from the database to the API means the API calls the database.
    expect(linkTargets(model, store).get(service)).toEqual({ from: service, to: store });
    expect(linkTargets(model, memory).get(service)).toEqual({ from: service, to: memory });
    // Two parts of one tier keep the drag direction.
    const peer = model.addPart(api.id, { x: 800, y: 240 });
    expect(linkTargets(model, service).get(peer)).toEqual({ from: service, to: peer });
    expect(linkTargets(model, peer).get(service)).toEqual({ from: peer, to: service });
  });

  it("offers nothing while editing is paused or the level fixes its links", () => {
    const { model, service } = fixture();
    model.editingEnabled.value = false;
    expect(linkTargets(model, service).size).toBe(0);
    model.editingEnabled.value = true;
    const given = simulationSnapshot(model.doc);
    const tune = new BoardModel(createDocument(given), catalog, { type: "tune", given });
    expect(tune.fixedTopology).toBe(true);
    expect(tune.canEditLinks).toBe(false);
    expect(linkTargets(tune, service).size).toBe(0);
    expect(tune.canConnect(service, given.parts[2]?.id ?? "")).toBe(false);
    tune.destroy();
  });
});

describe("drag to connect", () => {
  const record = (model: BoardModel) => {
    const values: (LinkDrag | null)[] = [];
    const stop = model.linking.subscribe((value) => values.push(value));
    return { values, stop };
  };

  it("previews without document writes and connects once on a valid drop", () => {
    const { model, service, store } = fixture();
    const calls: [string, string][] = [];
    let writes = 0;
    model.doc.on("update", () => writes++);
    const { values, stop } = record(model);
    const gesture = linkGesture(model, service, "right", { x: 544, y: 44 }, (from, to) =>
      calls.push([from, to]),
    );
    gesture.move({ x: 650, y: 60 });
    expect(model.linking.peek()?.target).toBeNull();
    gesture.move({ x: 820, y: 40 });
    expect(model.linking.peek()?.target).toBe(store);
    expect(writes).toBe(0);
    expect(gesture.drop({ x: 820, y: 40 })).toBe("connect");
    expect(calls).toEqual([[service, store]]);
    expect(model.linking.peek()).toBeNull();
    // The last value before null carries the outcome for the renderer.
    expect(values.at(-2)?.end).toBe("connect");
    gesture.drop({ x: 820, y: 40 });
    expect(calls).toHaveLength(1);
    stop();
  });

  it("refuses a drop on a part that cannot take the link and cancels on the empty board", () => {
    const { model, users, service } = fixture();
    const calls: [string, string][] = [];
    const { values, stop } = record(model);
    const refused = linkGesture(model, service, "left", { x: 400, y: 44 }, (from, to) =>
      calls.push([from, to]),
    );
    expect(refused.drop({ x: 60, y: 40 })).toBe("reject");
    expect(values.at(-2)).toMatchObject({ end: "reject", target: users });
    const cancelled = linkGesture(model, service, "right", { x: 544, y: 44 }, (from, to) =>
      calls.push([from, to]),
    );
    cancelled.move({ x: 700, y: 400 });
    expect(cancelled.drop({ x: 700, y: 400 })).toBe("cancel");
    // Releasing over the source itself is a cancel too.
    const back = linkGesture(model, service, "right", { x: 544, y: 44 }, (from, to) =>
      calls.push([from, to]),
    );
    expect(back.drop({ x: 470, y: 44 })).toBe("cancel");
    expect(calls).toEqual([]);
    expect(model.linking.peek()).toBeNull();
    stop();
  });

  it("uses the reverse direction for a drag from the callee", () => {
    const { model, service, store } = fixture();
    const calls: [string, string][] = [];
    const gesture = linkGesture(model, store, "left", { x: 800, y: 44 }, (from, to) =>
      calls.push([from, to]),
    );
    expect(gesture.drop({ x: 470, y: 44 })).toBe("connect");
    expect(calls).toEqual([[service, store]]);
  });
});
