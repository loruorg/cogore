import type { PartGauge, PartSpec } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import database from "../../../content/catalog/parts/db.postgres.json";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import { houseThemes } from "../../../ui/src/themes";
import { createDocument } from "../doc/document";
import { BoardModel } from "../model/board";
import { linkPorts } from "../route/ports";
import { colorContrast } from "./heat-color";
import { BoardMotion } from "./motion";
import {
  crackValue,
  dimValue,
  dropValue,
  failValue,
  heatValue,
  meterValue,
  queueLevel,
  queueValue,
  ROLE,
  STATE_FLOATS,
  settleScale,
} from "./node-state";
import { paintPalette, resolvePaint } from "./paint-state";
import { scenePrimitives } from "./scene";
import { SceneCache } from "./scene-cache";
import { cssBoardColors } from "./svg";

function setup() {
  const model = new BoardModel(
    createDocument(),
    new Map([api, database].map((part) => [part.id, part as PartSpec])),
  );
  const first = model.addPart(api.id, { x: 0, y: 0 });
  return { model, first, motion: new BoardMotion(model.scene, 1000) };
}
const gauges = (id: string, cpu: number, extra: Partial<PartGauge> = {}) =>
  new Map([
    [id, { cpu, ram: 0, disk: 0, queue: 0, err: 0, state: "ready", ...extra } as PartGauge],
  ]);
const heat = (motion: BoardMotion, id: string) => {
  const at = motion.slot(id) * STATE_FLOATS;
  return {
    from: motion.data[at],
    to: motion.data[at + 1],
    start: motion.data[at + 2],
    duration: motion.data[at + 3],
  };
};

describe("retained board motion", () => {
  it("cracks a failed part, dims its callers hop by hop, and heals in reverse", () => {
    const { model, motion, first } = setup();
    const second = model.addPart(database.id, { x: 400, y: 0 });
    const third = model.addPart(database.id, { x: 800, y: 0 });
    const ab = model.connect(first, second);
    const bc = model.connect(second, third);
    motion.sync(model.scene, 1000);
    motion.finish();
    motion.gauges(gauges(third, 0, { state: "failed" }), 2000);
    const t = 1000;
    const failed = motion.slot(third);
    expect(failValue(motion.data, failed, t)).toBe(0);
    expect(crackValue(motion.data, failed, t + 80)).toBeCloseTo(0.5, 5);
    expect(failValue(motion.data, failed, t + 200)).toBe(1);
    // Hop 0 is the link into the failed part, hop 1 its caller, then the next link.
    expect(dimValue(motion.data, motion.slot(bc), t + 90)).toBe(1);
    expect(dimValue(motion.data, motion.slot(second), t + 90)).toBe(0);
    expect(dimValue(motion.data, motion.slot(second), t + 180)).toBe(1);
    expect(dimValue(motion.data, motion.slot(ab), t + 135)).toBeCloseTo(0.5, 5);
    expect(dimValue(motion.data, motion.slot(first), t + 270)).toBe(1);
    expect(motion.active(2000 + 250)).toBe(true);
    motion.gauges(gauges(third, 0), 3000);
    const heal = 2000;
    expect(crackValue(motion.data, failed, heal + 80)).toBeCloseTo(0.5, 5);
    expect(crackValue(motion.data, failed, heal + 160)).toBe(0);
    // Callers light again outward from the healed part.
    expect(dimValue(motion.data, motion.slot(bc), heal + 90)).toBe(0);
    expect(dimValue(motion.data, motion.slot(first), heal + 180)).toBe(1);
    expect(dimValue(motion.data, motion.slot(first), heal + 270)).toBe(0);
    model.destroy();
  });
  it("lights queue segments at once and drains one per 40 ms", () => {
    const { model, motion, first } = setup();
    const slot = motion.slot(first);
    expect([0, 1, 2, 3, 4, 127, 128, 9999].map(queueLevel)).toEqual([0, 1, 2, 2, 3, 7, 8, 8]);
    motion.gauges(gauges(first, 0, { queue: 200 }), 1000);
    motion.gauges(gauges(first, 0, { queue: 1 }), 1100);
    expect(queueValue(motion.data, slot, 100)).toBe(8);
    expect(queueValue(motion.data, slot, 139)).toBe(8);
    expect(queueValue(motion.data, slot, 140)).toBe(7);
    expect(queueValue(motion.data, slot, 100 + 7 * 40)).toBe(1);
    expect(queueValue(motion.data, slot, 2000)).toBe(1);
    model.destroy();
  });
  it("settles a placed part from 1.04 to 1 and eases a released drag offset to zero", () => {
    const { model, motion } = setup();
    const next = model.addPart(database.id, { x: 400, y: 0 });
    motion.sync(model.scene, 1100);
    const slot = motion.slot(next);
    expect(settleScale(motion.data, slot, 100)).toBeCloseTo(1.04, 6);
    expect(settleScale(motion.data, slot, 230)).toBeLessThan(1);
    expect(settleScale(motion.data, slot, 100 + 320)).toBe(1);
    motion.drop(new Map([[next, { dx: 4, dy: -3 }]]), 2000);
    expect(dropValue(motion.data, slot, 1000)).toBe(1);
    expect(dropValue(motion.data, slot, 1110)).toBeLessThan(0.3);
    expect(dropValue(motion.data, slot, 1220)).toBe(0);
    expect(motion.active(2219)).toBe(true);
    model.destroy();
  });
  it("solders the exact top and bottom route endpoints after a vertical connection", () => {
    const { model, motion, first } = setup();
    const next = model.addPart(database.id, { x: 0, y: 400 });
    const link = model.connect(first, next);
    motion.sync(model.scene, 1100);
    const ports = linkPorts(model.scene, link);
    expect(ports?.fromSide).toBe("bottom");
    expect(ports?.toSide).toBe("top");
    if (!ports) throw new Error("Missing endpoints");
    const primitives = scenePrimitives(model, { colors: cssBoardColors, motion });
    for (const [point, delay] of [
      [ports.from, 0],
      [ports.to, 280],
    ] as const) {
      // A port is a round dot centered on the exact endpoint.
      const pad = primitives.find(
        (item) =>
          item.kind === "path" &&
          item.motion?.kind === "solder" &&
          item.points.length === 2 &&
          item.points.every((p) => Math.abs(p.x - point.x) < 0.02 && p.y === point.y),
      );
      expect(pad?.motion?.start).toBe((motion.links.get(link) ?? 0) + delay);
    }
    model.destroy();
  });
  it("starts with filled pads, then fills new pads in pin order before trace energy", () => {
    const { model, motion, first } = setup();
    expect(motion.active(1000)).toBe(false);
    expect(motion.nodes.get(first)?.pads).toEqual(Array(8).fill(-1));
    const next = model.addPart(database.id, { x: 400, y: 0 });
    motion.sync(model.scene, 1100);
    expect(motion.nodes.get(next)?.pads).toEqual([100, 118, 136, 154, 172, 190, 208, 226]);
    const link = model.connect(first, next);
    motion.sync(model.scene, 1101);
    expect(motion.links.get(link)).toBe(316);
    expect(motion.nodes.get(next)?.pads).toEqual([100, 118, 136, 154, 172, 190, 208, 226]);
    expect(motion.active(1795)).toBe(true);
    expect(motion.active(1796)).toBe(false);
    const saved = motion.nodes.get(next);
    motion.sync(model.scene, 1800);
    expect(motion.nodes.get(next)).toBe(saved);
    model.destroy();
  });
  it("interrupted heat starts from its displayed value and identical gauges do not restart it", () => {
    const { model, motion, first } = setup();
    const slot = motion.slot(first);
    motion.gauges(gauges(first, 255), 1000);
    expect(motion.active(1000)).toBe(false);
    const revision = motion.revision;
    motion.gauges(gauges(first, 0), 1100);
    expect(motion.revision).toBeGreaterThan(revision);
    expect(heat(motion, first).duration).toBe(600);
    const displayed = heatValue(motion.data, slot, 400);
    expect(displayed).toBe(0.5);
    motion.gauges(gauges(first, 255), 1400);
    expect(heat(motion, first).from).toBeCloseTo(displayed, 6);
    expect(heat(motion, first).duration).toBe(250);
    const rising = heat(motion, first);
    motion.gauges(gauges(first, 255), 1500);
    expect(heat(motion, first)).toEqual(rising);
    expect(motion.active(1650)).toBe(false);
    model.destroy();
  });
  it("reports when parts are cool and when one-shot motion ends", () => {
    const { model, motion, first } = setup();
    motion.gauges(gauges(first, 255), 1000);
    expect(motion.coolAt(0.6)).toBe(Infinity);
    motion.gauges(gauges(first, 0), 1100);
    expect(motion.coolAt(0.6)).toBe(700);
    expect(motion.hottest(400)).toBe(0.5);
    // Heat tweens count only on request: the win sequence can wait for land and energize alone.
    expect(motion.deadline(true)).toBe(700);
    expect(motion.deadline(false)).toBe(0);
    const next = model.addPart(database.id, { x: 400, y: 0 });
    model.connect(first, next);
    motion.sync(model.scene, 1200);
    expect(motion.deadline(false)).toBe(200 + 216 + 480);
    model.destroy();
  });
  it("gauges change state values only, so retained scene geometry is reused", () => {
    const { model, motion, first } = setup();
    const cache = new SceneCache();
    const options = { colors: cssBoardColors, motion, zoom: 1 };
    const before = scenePrimitives(model, options, cache);
    motion.gauges(gauges(first, 250, { queue: 40, state: "saturated" }), 1100);
    const after = scenePrimitives(model, options, cache);
    expect(after.every((item, index) => item === before[index])).toBe(true);
    const slot = motion.slot(first);
    expect(meterValue(motion.data, slot, 100)).toBeCloseTo(250 / 255, 6);
    expect(queueValue(motion.data, slot, 100)).toBe(queueLevel(40));
    expect(before.filter((item) => item.role === ROLE.queue)).toHaveLength(8);
    expect(before.filter((item) => item.role === ROLE.crack)).toHaveLength(5);
    model.destroy();
  });
  it("finishing motion updates retained geometry and never replays it after a setting change", () => {
    const { model, motion, first } = setup();
    const next = model.addPart(database.id, { x: 400, y: 0 });
    const link = model.connect(first, next);
    motion.sync(model.scene, 1100);
    motion.gauges(gauges(next, 255), 1100);
    motion.gauges(gauges(next, 0), 1200);
    const options = { colors: cssBoardColors, motion, zoom: 1 },
      cache = new SceneCache();
    const before = scenePrimitives(model, options, cache);
    expect(before.some((item) => item.motion?.kind === "energize")).toBe(true);
    motion.finish();
    const after = scenePrimitives(model, options, cache);
    expect(after).toEqual(scenePrimitives(model, options));
    expect(
      after.some((item) => item.motion?.kind === "energize" || item.motion?.kind === "solder"),
    ).toBe(false);
    expect(heat(motion, next).duration).toBe(0);
    expect(heat(motion, next).from).toBe(0);
    expect(settleScale(motion.data, motion.slot(next), 200)).toBe(1);
    expect(motion.active(1200)).toBe(false);
    motion.sync(model.scene, 1201);
    expect(motion.links.get(link)).toBe(-1);
    model.delete([next]);
    motion.sync(model.scene, 1300);
    expect(motion.nodes.has(next)).toBe(false);
    expect(motion.links.has(link)).toBe(false);
    model.destroy();
  });
  it("pausing settles heat while an edit's solder and energy can finish", () => {
    const { model, motion, first } = setup();
    motion.gauges(gauges(first, 255), 1000);
    motion.gauges(gauges(first, 0), 1100);
    motion.finish(true);
    expect(motion.active(1100)).toBe(false);
    const next = model.addPart(database.id, { x: 400, y: 0 });
    model.connect(first, next);
    motion.sync(model.scene, 1200);
    motion.finish(true);
    expect(motion.active(1200)).toBe(true);
    expect(motion.active(2000)).toBe(false);
    model.destroy();
  });
});

it("a hot part keeps its body and its text; only the halo and the outline show heat", () => {
  const rgb = (hex: string) =>
    [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16) / 255);
  for (const theme of houseThemes) {
    const chip = rgb(theme.colors.chip),
      ink = rgb(theme.colors["chip-ink"]),
      muted = rgb(theme.colors["silk-muted"]);
    expect(colorContrast(chip, ink), theme.id).toBeGreaterThanOrEqual(4.5);
    expect(colorContrast(chip, muted), theme.id).toBeGreaterThanOrEqual(4.5);
    const colors = {
      ...cssBoardColors,
      hot: theme.colors.hot,
      copperHot: theme.colors["copper-hot"],
      mask: theme.colors.mask,
    };
    const read = (css: string) => rgb(css);
    const palette = () => paintPalette(colors, read);
    const states = { data: new Float32Array(STATE_FLOATS), slots: 1, revision: 1 };
    states.data.set([1, 1, 0, 0, 1, 1, 0, 0]);
    const at = (role: number, color: string, fill?: string) =>
      resolvePaint(
        {
          kind: "path",
          points: [],
          color,
          width: 1,
          ...(fill ? { fill } : {}),
          slot: 0,
          role: role as (typeof ROLE)[keyof typeof ROLE],
        },
        states,
        0,
        palette,
        read,
        colors.hot,
      );
    expect(at(ROLE.body, theme.colors.chip, theme.colors.chip), theme.id).toEqual({});
    expect(at(ROLE.ink, theme.colors["chip-ink"]), theme.id).toEqual({});
    expect(at(ROLE.edge, theme.colors.copper)?.color).toEqual(rgb(theme.colors.hot));
    expect(at(ROLE.glow, theme.colors.hot, theme.colors.hot)?.alpha).toBeCloseTo(0.7, 6);
    // A cool part has no halo.
    states.data.set([0, 0]);
    expect(at(ROLE.glow, theme.colors.hot, theme.colors.hot)).toBeNull();
  }
});
