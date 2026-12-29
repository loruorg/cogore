import type { PartSpec } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import cache from "../../../content/catalog/parts/cache.redis.json";
import db from "../../../content/catalog/parts/db.postgres.json";
import host from "../../../content/catalog/parts/host.vps.2-8.json";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import { createDocument } from "../doc/document";
import { BoardModel } from "../model/board";
import { type PlacementTarget, placementGesture, placementTarget, placePart } from "./placement";

function fixture() {
  const model = new BoardModel(
    createDocument(),
    new Map([api, cache, db, host].map((part) => [part.id, part as PartSpec])),
  );
  const from = model.addPart(api.id, { x: 0, y: 0 });
  const to = model.addPart(db.id, { x: 400, y: 0 });
  const link = model.connect(from, to);
  model.scene.routes.set(link, [
    { x: 144, y: 48 },
    { x: 400, y: 48 },
  ]);
  return { model, link };
}

describe("tray placement", () => {
  for (const zoom of [0.5, 1, 2]) {
    it(`splices a recorded drop within 20 CSS pixels at zoom ${zoom} in one undo`, () => {
      const { model, link } = fixture();
      model.camera.value = { x: 20, y: 60, zoom };
      let ghost: PlacementTarget | undefined;
      let writes = 0;
      model.doc.on("update", () => writes++);
      const gesture = placementGesture(model, cache.id, (value) => {
        ghost = value;
      });
      const trace = [
        { x: 20 + 272 * zoom, y: 60 + 48 * zoom + 100 },
        { x: 20 + 272 * zoom, y: 60 + 48 * zoom + 40 },
        { x: 20 + 272 * zoom, y: 60 + 48 * zoom + 19.9 },
      ];
      for (const point of trace) gesture.move(point);
      expect(ghost?.linkId).toBe(link);
      expect(writes).toBe(0);
      expect(model.scene.nodes.size).toBe(2);
      const end = trace.at(-1);
      if (!end) throw new Error("Missing recorded drop.");
      gesture.drop(end);
      expect(ghost).toBeUndefined();
      expect(writes).toBe(1);
      expect(model.scene.nodes.size).toBe(3);
      expect(model.scene.links.size).toBe(2);
      expect(model.scene.links.has(link)).toBe(false);
      expect([...model.scene.links.values()].map((link) => link.protocol).sort()).toEqual([
        "resp",
        "sql",
      ]);
      gesture.drop(end);
      expect(writes).toBe(1);
      model.undo();
      expect(model.scene.nodes.size).toBe(2);
      expect(model.scene.links.has(link)).toBe(true);
      model.destroy();
    });
  }

  it("places freely beyond the tolerance and preserves the old trace", () => {
    const { model, link } = fixture();
    const target = placementTarget(model, cache.id, { x: 272, y: 69 });
    expect(target.linkId).toBeNull();
    const id = placePart(model, target);
    expect(model.scene.nodes.get(id)).toMatchObject({ x: 200, y: 24 });
    expect(model.scene.links.has(link)).toBe(true);
    expect(model.scene.links.size).toBe(1);
    model.destroy();
  });

  it("does not splice into a cut trace or insert a zone as a part", () => {
    const { model, link } = fixture();
    expect(model.canSplice(host.id, link)).toBe(false);
    expect(placementTarget(model, host.id, { x: 272, y: 48 }).linkId).toBeNull();
    model.setConnection(link, { cut: true });
    expect(placementTarget(model, cache.id, { x: 272, y: 48 }).linkId).toBeNull();
    model.destroy();
  });

  it("cancels without a document write and rejects a stale or read-only drop", () => {
    const { model, link } = fixture();
    const target = placementTarget(model, cache.id, { x: 272, y: 48 });
    const gesture = placementGesture(model, cache.id, () => {});
    gesture.move({ x: 272, y: 48 });
    gesture.cancel();
    gesture.drop({ x: 272, y: 48 });
    expect(model.scene.nodes.size).toBe(2);
    model.readOnly.value = true;
    expect(model.canSplice(cache.id, link)).toBe(false);
    expect(() => placePart(model, target)).toThrow();
    model.readOnly.value = false;
    model.delete([link]);
    expect(() => placePart(model, target)).toThrow();
    expect(model.scene.nodes.size).toBe(2);
    model.destroy();
  });
});
