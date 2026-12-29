import type { PartSpec } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import db from "../../../content/catalog/parts/db.postgres.json";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import { createDocument } from "../doc/document";
import { linkGesture } from "../input/connect";
import { BoardModel } from "../model/board";
import {
  CANCEL_MS,
  LinkPaint,
  laneLoop,
  type OverlayState,
  overlayPrimitives,
  REFUSE_FADE_MS,
  REFUSE_HOLD_MS,
  SNAP_MS,
  tint,
  trimPolyline,
} from "./overlay";
import type { BoardColors, Primitive } from "./scene";

const colors: BoardColors = {
  mask: "#2b1013",
  maskRaised: "#361619",
  silk: "#f1e7e2",
  silkMuted: "#c2aaa4",
  copper: "#b8744c",
  copperHot: "#e9a77a",
  pad: "#d5b46b",
  chip: "#161011",
  chipInk: "#efe3dd",
  signal: "#ffe2c6",
  ok: "#a9cfa4",
  warn: "#e2c063",
  hot: "#f08d5c",
  fail: "#8d8486",
};
function fixture() {
  const model = new BoardModel(
    createDocument(),
    new Map([api, db].map((part) => [part.id, part as PartSpec])),
  );
  const service = model.addPart(api.id, { x: 0, y: 0 });
  const store = model.addPart(db.id, { x: 400, y: 0 });
  model.select([]);
  return { model, service, store };
}
const base: OverlayState = { hover: null, handles: true, selected: null, moving: false };
const paths = (out: Primitive[]) =>
  out.filter((item): item is Extract<Primitive, { kind: "path" }> => item.kind === "path");

describe("link paint", () => {
  it("eases into a snap, then removes a connected trace at once", () => {
    const { model, service, store } = fixture();
    const paint = new LinkPaint();
    let now = 0;
    const stop = model.linking.subscribe((value) => paint.update(model, value, now));
    const gesture = linkGesture(model, service, "right", { x: 144, y: 44 }, () => {});
    gesture.move({ x: 300, y: 100 });
    expect(paint.advance(model, now, false)).toBe(false);
    expect(paint.link?.end).toEqual({ x: 300, y: 100 });
    now = 100;
    gesture.move({ x: 470, y: 44 });
    expect(model.linking.peek()?.target).toBe(store);
    // The end eases toward the target's facing pad, then rests on it.
    expect(paint.advance(model, now + SNAP_MS / 2, false)).toBe(true);
    expect(paint.link?.end.x).toBeGreaterThan(300);
    expect(paint.link?.end.x).toBeLessThan(400);
    paint.advance(model, now + SNAP_MS, false);
    expect(paint.link).toMatchObject({ end: { x: 400, y: 44 }, snapped: true, alpha: 1 });
    now = 300;
    gesture.drop({ x: 470, y: 44 });
    expect(paint.advance(model, now, false)).toBe(false);
    expect(paint.link).toBeUndefined();
    stop();
  });

  it("fades a cancelled trace and flashes a refusal once", () => {
    const { model, service } = fixture();
    const paint = new LinkPaint();
    let now = 0;
    const stop = model.linking.subscribe((value) => paint.update(model, value, now));
    const cancelled = linkGesture(model, service, "right", { x: 144, y: 44 }, () => {});
    cancelled.move({ x: 300, y: 300 });
    paint.advance(model, now, false);
    cancelled.drop({ x: 300, y: 300 });
    expect(paint.advance(model, CANCEL_MS / 2, false)).toBe(true);
    expect(paint.link?.alpha).toBeCloseTo(0.5);
    paint.advance(model, CANCEL_MS, false);
    expect(paint.link).toBeUndefined();
    // A refused drop: the outline holds, then fades, and is gone after hold plus fade.
    now = 1000;
    paint.update(model, null, now);
    const refused = linkGesture(model, service, "left", { x: 0, y: 44 }, () => {});
    refused.move({ x: 0, y: 44 });
    model.linking.value = {
      ...(model.linking.peek() ?? refused.value),
      target: "x",
      end: "reject",
    };
    paint.advance(model, now + REFUSE_HOLD_MS - 1, false);
    expect(paint.reject).toEqual({ id: "x", alpha: 1 });
    paint.advance(model, now + REFUSE_HOLD_MS + REFUSE_FADE_MS / 2, false);
    expect(paint.reject?.alpha).toBeCloseTo(0.5);
    expect(paint.advance(model, now + REFUSE_HOLD_MS + REFUSE_FADE_MS, false)).toBe(false);
    expect(paint.reject).toBeUndefined();
    refused.cancel();
    stop();
  });

  it("uses end states with reduced motion", () => {
    const { model, service, store } = fixture();
    const paint = new LinkPaint();
    const stop = model.linking.subscribe((value) => paint.update(model, value, 0));
    const gesture = linkGesture(model, service, "right", { x: 144, y: 44 }, () => {});
    gesture.move({ x: 300, y: 100 });
    paint.advance(model, 0, true);
    gesture.move({ x: 470, y: 44 });
    expect(paint.advance(model, 1, true)).toBe(false);
    expect(paint.link?.end).toEqual({ x: 400, y: 44 });
    expect(model.linking.peek()?.target).toBe(store);
    gesture.cancel();
    paint.advance(model, 2, true);
    expect(paint.link).toBeUndefined();
    stop();
  });
});

describe("overlay marks", () => {
  it("draws handles on the one selected part and a breathing glow around a hinted part", () => {
    const { model, service } = fixture();
    const out: Primitive[] = [];
    overlayPrimitives(
      out,
      model,
      { ...base, selected: service, hint: { nodeId: service, start: 0 } },
      colors,
      1,
    );
    const glowing = paths(out).filter((item) => item.motion?.kind === "breathe");
    expect(glowing).toHaveLength(1);
    expect(glowing[0]).toMatchObject({ closed: true, color: colors.copperHot });
    expect(glowing[0]?.radius).toBeGreaterThan(10);
    // Two handles: each a stub, a filled round pad and a plus.
    const pads = paths(out).filter((item) => item.closed && item.fill === colors.pad);
    expect(pads).toHaveLength(2);
    expect(pads.every((item) => item.radius !== undefined)).toBe(true);
    expect(pads.map((item) => Math.round(item.points[0]?.y ?? 0))).toEqual([37, 37]);
    const none: Primitive[] = [];
    overlayPrimitives(none, model, { ...base, selected: service, handles: false }, colors, 1);
    expect(none).toEqual([]);
  });

  it("outlines targets, dims the rest, and marks a refusing part during a drag", () => {
    const { model, service, store } = fixture();
    const third = model.addPart(api.id, { x: 0, y: 300 });
    const gesture = linkGesture(model, store, "left", { x: 400, y: 44 }, () => {});
    // Fill the API inputs so the second API cannot take the link.
    const drag = { ...gesture.value, targets: new Map([[service, { from: service, to: store }]]) };
    const out: Primitive[] = [];
    overlayPrimitives(
      out,
      model,
      {
        ...base,
        link: {
          drag: { ...drag, target: third },
          end: { x: 60, y: 340 },
          snapped: false,
          alpha: 1,
        },
      },
      colors,
      1,
    );
    const items = paths(out);
    expect(items.some((item) => item.color === colors.pad && item.closed && !item.fill)).toBe(true);
    expect(items.some((item) => item.fill?.startsWith("rgb(43 16 19 /"))).toBe(true);
    expect(items.filter((item) => item.color === colors.fail).length).toBeGreaterThanOrEqual(2);
    gesture.cancel();
  });

  it("builds a closed lane around a trimmed trace and quantizes tints", () => {
    const trimmed = trimPolyline(
      [
        { x: 0, y: 0 },
        { x: 100, y: 0 },
        { x: 150, y: 50 },
      ],
      10,
    );
    expect(trimmed[0]).toEqual({ x: 10, y: 0 });
    expect(trimmed.at(-1)?.x).toBeCloseTo(150 - 10 / Math.SQRT2);
    const lane = laneLoop(trimmed, 5);
    expect(lane[0]).toEqual(lane.at(-1));
    expect(lane.length).toBe(trimmed.length * 2 + 5);
    expect(tint("#ffffff", 0.51)).toBe("rgb(255 255 255 / 0.5)");
    expect(tint("#ffffff", 1)).toBe("#ffffff");
    expect(tint("var(--mask)", 0.5)).toBeUndefined();
  });
});
