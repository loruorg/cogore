import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  POOL_DEFAULT,
  POOL_LAYOUT,
  POOL_SETS,
  type PoolMode,
  type PoolSet,
  poolRoutes,
  replicaBox,
  type SlotTone,
} from "../models/pool";
import { setAttrs, setRef } from "../models/sets";
import { can, chip, rect, vias } from "../parts";
import type { Scene } from "../scene";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";
import { bench, scatter, server, TOP, traces } from "./common";

const W = 520;

type Box = { x: number; y: number; w: number; d: number };

const tone = (value: SlotTone | undefined) => ({
  "data-on": value === "on" ? "" : undefined,
  "data-hot": value === "hot" ? "" : undefined,
  "data-run": value === "run" ? "" : undefined,
});

/** A grid of cells in a box: `cls` cells keyed by `key`, in the tones of `tones`. */
function cells(
  scene: Scene,
  box: Box,
  cols: number,
  rows: number,
  z: number,
  cls: string,
  key: string,
  tones: readonly SlotTone[],
  prefix = "",
) {
  const gap = 1;
  const cw = (box.w - gap * (cols - 1)) / cols;
  const cd = (box.d - gap * (rows - 1)) / rows;
  let text = "";
  for (let i = 0; i < cols * rows; i++)
    text += el("path", {
      class: cls,
      [key]: `${prefix}${i}`,
      ...tone(tones[i]),
      d: rect(
        scene.cam,
        box.x + (i % cols) * (cw + gap),
        box.y + Math.floor(i / cols) * (cd + gap),
        cw,
        cd,
        z,
        0.4,
      ),
    });
  return text;
}

/** An empty footprint: an outline and bare pads on both sides, where a part can land. */
function footprint(scene: Scene, box: Box, legs: readonly number[], z: number, right = true) {
  const cam = scene.cam;
  return (
    el("path", {
      class: "silk",
      d: onFloor(cam, chamfer(box.x - 5, box.y - 2.5, box.w + 10, box.d + 5, 2), z, true),
    }) +
    legs
      .flatMap((y) => [
        el("path", { class: "pd-bare", d: rect(cam, box.x - 3.6, y - 1.2, 4, 2.4, z) }),
        right
          ? el("path", { class: "pd-bare", d: rect(cam, box.x + box.w - 0.4, y - 1.2, 4, 2.4, z) })
          : "",
      ])
      .join("")
  );
}

/** Twelve replicas on three row buses, a pooler on the middle footprint, a database. */
function replicas(scene: Scene, mode: PoolMode) {
  const L = POOL_LAYOUT.replicas;
  const cam = scene.cam;
  const routes = poolRoutes(POOL_SETS["connection-pooling"] as PoolSet);
  if (routes.kind !== "replicas") return;
  bench(scene, {
    ...L.board,
    label: [130, 92],
    print: (z) =>
      traces(cam, [...routes.buses, ...routes.stubs, ...routes.links], z) +
      footprint(scene, L.pooler, L.legs, z) +
      el("g", { "data-k": "marks" }),
  });
  mode.callers.forEach((pads, r) => {
    const box = replicaBox(r);
    chip(scene, {
      ...box,
      z: TOP,
      h: 3,
      cut: 2,
      legs: { y1: [box.x + box.w / 2] },
      print: (z) =>
        cells(
          scene,
          { x: box.x + 3, y: box.y + 2.5, w: box.w - 6, d: box.d - 5 },
          2,
          2,
          z,
          "pl-c",
          "data-c",
          pads,
          `${r}-`,
        ),
    });
  });
  scene.part({ "data-k": "middle", style: mode.middle ? undefined : "display:none" }, (part) =>
    chip(part, {
      ...L.pooler,
      z: TOP,
      h: 3.5,
      cut: 2.5,
      legs: { x0: L.legs, x1: L.legs },
      mark: true,
      print: (z) =>
        el("path", {
          class: "silk",
          d:
            onFloor(
              cam,
              [
                [L.pooler.x + 6, L.legs[0]],
                [L.pooler.x + 10, L.legs[0]],
                [L.pooler.x + 14, L.legs[1]],
                [L.pooler.x + 18, L.legs[1]],
              ],
              z,
            ) +
            onFloor(
              cam,
              [
                [L.pooler.x + 6, L.legs[2]],
                [L.pooler.x + 10, L.legs[2]],
                [L.pooler.x + 14, L.legs[1]],
              ],
              z,
            ),
        }) +
        el("path", {
          class: "fx-lamp",
          d: rect(cam, L.pooler.x + L.pooler.w - 8, L.pooler.y + L.pooler.d - 6, 4, 2.6, z),
        }),
    }),
  );
  const t = L.target;
  scene.part({ "data-k": "target" }, (part) =>
    chip(part, {
      ...t,
      z: TOP,
      h: 5,
      cut: 3,
      legs: { x0: L.legs },
      mark: true,
      lid: { inset: 5, h: 1.6 },
      print: (z) =>
        cells(
          part,
          { x: t.x + 8, y: t.y + 8, w: t.w - 16, d: t.d - 16 },
          t.cols,
          t.rows,
          z,
          "pl-s",
          "data-s",
          mode.slots,
        ),
    }),
  );
  can(scene, 214, 110, 4.5, TOP, 10);
  scatter(scene, [
    [112, 14, "x"],
    [110, 100, "x"],
    [160, 14, "y"],
  ]);
}

/** Checkout and batch callers, the shared worker pool, and a batch pool on the footprint. */
function split(scene: Scene, mode: PoolMode) {
  const L = POOL_LAYOUT.split;
  const cam = scene.cam;
  const routes = poolRoutes(POOL_SETS.bulkheads as PoolSet);
  if (routes.kind !== "split") return;
  const by = L.batch.y + L.batch.d / 2;
  bench(scene, {
    ...L.board,
    label: [60, 86],
    print: (z) =>
      traces(cam, [routes.checkout, routes.common], z) +
      el("path", {
        class: "tr",
        "data-route": "shared",
        "data-on": mode.middle ? undefined : "",
        d: onFloor(cam, routes.shared, z),
      }) +
      el("path", {
        class: "tr",
        "data-route": "own",
        "data-on": mode.middle ? "" : undefined,
        d: onFloor(cam, routes.own, z),
      }) +
      vias(cam, [[L.junction, by]], z) +
      footprint(scene, L.own, [by], z, false) +
      el("g", { "data-k": "marks" }),
  });
  const caller = (box: Box, pads: readonly SlotTone[], k: number, cols: number) => {
    const cy = box.y + box.d / 2;
    server(scene, {
      ...box,
      legs: { x1: [cy] },
      lid: false,
      lamp: false,
      print: (z) =>
        cells(
          scene,
          { x: box.x + 7, y: box.y + 4, w: box.w - 11, d: box.d - 8 },
          cols,
          pads.length / cols,
          z,
          "pl-c",
          "data-c",
          pads,
          `${k}-`,
        ),
    });
  };
  caller(L.checkout, mode.callers[0] ?? [], 0, 2);
  caller(L.batch, mode.callers[1] ?? [], 1, 4);
  const t = L.target;
  const ty = t.y + t.d / 2;
  chip(scene, {
    ...t,
    z: TOP,
    h: 4,
    cut: 3,
    legs: { x0: [ty - 6, ty + 6] },
    mark: true,
    print: (z) =>
      cells(
        scene,
        { x: t.x + 9, y: t.y + 6, w: t.w - 15, d: t.d - 12 },
        t.cols,
        t.rows,
        z,
        "pl-s",
        "data-s",
        mode.slots,
      ),
  });
  const o = L.own;
  scene.part({ "data-k": "middle", style: mode.middle ? undefined : "display:none" }, (part) =>
    chip(part, {
      ...o,
      z: TOP,
      h: 4,
      cut: 3,
      legs: { x0: [by] },
      mark: true,
      print: (z) =>
        cells(
          part,
          { x: o.x + 9, y: o.y + 5, w: o.w - 15, d: o.d - 10 },
          o.cols,
          o.rows,
          z,
          "pl-s",
          "data-x",
          mode.extra,
        ),
    }),
  );
  can(scene, 214, 100, 4.5, TOP, 8);
  scatter(scene, [
    [60, 10, "x"],
    [130, 96, "x"],
    [140, 10, "y"],
  ]);
}

/** An agent API that runs code, and a sandbox host with six sandbox slots. */
function sandbox(scene: Scene, mode: PoolMode) {
  const L = POOL_LAYOUT.sandbox;
  const cam = scene.cam;
  const routes = poolRoutes(POOL_SETS["sandboxed-code-execution"] as PoolSet);
  if (routes.kind !== "sandbox") return;
  bench(scene, {
    ...L.board,
    label: [60, 70],
    print: (z) => traces(cam, [routes.run, routes.answer], z) + el("g", { "data-k": "marks" }),
  });
  const c = L.caller;
  server(scene, {
    ...c,
    legs: { x1: [L.req, L.resp] },
    lamp: false,
    print: (z) =>
      cells(
        scene,
        { x: c.x + c.w / 2 - 3, y: c.y + c.d / 2 - 3, w: 6, d: 6 },
        1,
        1,
        z,
        "pl-c",
        "data-c",
        mode.callers[0] ?? [],
        "0-",
      ),
  });
  const t = L.target;
  chip(scene, {
    ...t,
    z: TOP,
    h: 3,
    cut: 3,
    material: "plastic",
    legs: { x0: [L.req, L.resp] },
    mark: true,
    print: (z) => {
      const gap = 4;
      const box = { x: t.x + 10, y: t.y + 8, w: t.w - 16, d: t.d - 16 };
      const cw = (box.w - gap * (t.cols - 1)) / t.cols;
      const cd = (box.d - gap * (t.rows - 1)) / t.rows;
      let text = "";
      for (let i = 0; i < t.cols * t.rows; i++) {
        const x = box.x + (i % t.cols) * (cw + gap);
        const y = box.y + Math.floor(i / t.cols) * (cd + gap);
        text += el("path", {
          class: "silk",
          d: onFloor(cam, chamfer(x - 1.2, y - 1.2, cw + 2.4, cd + 2.4, 1.2), z, true),
        });
        text += el("path", {
          class: "pl-s",
          "data-s": i,
          ...tone(mode.slots[i]),
          d: rect(cam, x, y, cw, cd, z, 0.8),
        });
      }
      return text;
    },
  });
  can(scene, 120, 20, 4.5, TOP, 10);
  scatter(scene, [
    [60, 14, "x"],
    [110, 80, "x"],
    [226, 50, "y"],
  ]);
}

/**
 * Shared slots on a board. Connection pooling: twelve replicas, each with four pads of five
 * connections, reach a database with 40 slots; hot pads are refused. Bulkheads: checkout and
 * batch callers share one worker pool, or batch gets its own. Sandboxes: a run waits while a
 * cold sandbox boots (hot), or takes a warm one (gold) at once.
 */
export function poolFigure(label: string, input?: unknown): BuiltFigure {
  const ref = setRef(input, POOL_SETS, POOL_DEFAULT);
  const set = POOL_SETS[ref.id] as PoolSet;
  const mode = set.modes[ref.mode] ?? set.modes[1];
  const board = POOL_LAYOUT[set.shape].board;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 9);
  const view = { pad: 8 };
  const H = fitHeight(extremes, W, view);
  const scene = stage(extremes, W, H, view);
  if (set.shape === "replicas") replicas(scene, mode);
  else if (set.shape === "split") split(scene, mode);
  else sandbox(scene, mode);
  return figureSvg("pool", scene, W, H, label, scene.render(), "", setAttrs(ref));
}
