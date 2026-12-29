import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import type { Camera } from "../iso";
import { LEASE_LAYOUT as L, LEASE, leaseRoutes, runnerLegs, writeRoutes } from "../models/lease";
import { can, chip, rect } from "../parts";
import type { Scene } from "../scene";
import { el } from "../svg";
import { bench, scatter, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/** Plan rectangle of the token cell on a runner's lid, and of its lamp. */
export function runnerMarks(r: 0 | 1) {
  const runner = L.runners[r];
  return {
    token: { x: runner.x + 10, y: runner.y + 9, w: 10, d: 6 },
    lamp: { x: runner.x + runner.w - 12, y: runner.y + runner.d - 11, w: 4, d: 2.6 },
  };
}

function runner(scene: Scene, cam: Camera, r: 0 | 1, holds: boolean) {
  const o = L.runners[r];
  const legs = runnerLegs(r);
  const marks = runnerMarks(r);
  chip(scene, {
    ...o,
    z: TOP,
    h: 3,
    cut: 2.5,
    legs: { x0: [...legs.lock], x1: [...legs.store] },
    mark: true,
    lid: { inset: 5, h: 1.6 },
    print: (z) =>
      el("path", {
        class: "tok",
        "data-tok": r,
        "data-on": holds ? "" : undefined,
        d: rect(cam, marks.token.x, marks.token.y, marks.token.w, marks.token.d, z, 0.8),
      }) +
      el("path", {
        class: "fx-lamp",
        "data-lamp": "",
        d: rect(cam, marks.lamp.x, marks.lamp.y, marks.lamp.w, marks.lamp.d, z),
      }),
  });
}

/**
 * Coordination on a board: a lock service with a lease timer and a holder pad for each
 * runner, two runners with a token cell, and a store with a seen token and data cells. The
 * still frame is the end of a turn: runner B holds the new lease, and the store rejected the
 * late write of runner A.
 */
export function leaseFigure(label: string): BuiltFigure {
  const { board, lock, store } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const routes = ([0, 1] as const).flatMap((r) => {
    const a = leaseRoutes(r);
    const b = writeRoutes(r);
    return [a.ask, a.grant, b.write, b.answer];
  });
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [160, 88],
    print: (z) => traces(cam, routes, z, "tr-thin") + el("g", { "data-k": "marks" }),
  });
  chip(scene, {
    ...lock,
    z: TOP,
    h: 4,
    cut: 3,
    legs: { x1: L.lockLegs.flat() },
    mark: true,
    print: (z) =>
      Array.from({ length: LEASE.timer }, (_, i) =>
        el("path", {
          class: "tm",
          "data-tm": i,
          "data-on": "",
          d: rect(cam, lock.x + 6 + i * 3.2, lock.y + lock.d - 10, 2.4, 5, z, 0.3),
        }),
      ).join("") +
      ([0, 1] as const)
        .map((r) =>
          el("path", {
            class: "tok",
            "data-holder": r,
            "data-on": r === 1 ? "" : undefined,
            d: rect(
              cam,
              lock.x + lock.w - 12,
              (L.lockLegs[r][0] + L.lockLegs[r][1]) / 2 - 2.5,
              6,
              5,
              z,
              0.8,
            ),
          }),
        )
        .join(""),
  });
  ([0, 1] as const).forEach((r) => {
    scene.part({ "data-k": `runner-${r}` }, (part) => runner(part, cam, r, r === 1));
  });
  scene.part({ "data-k": "store" }, (part) =>
    chip(part, {
      ...store,
      z: TOP,
      h: 4,
      cut: 3,
      legs: { x0: L.storeLegs.flat() },
      mark: true,
      print: (z) =>
        el("path", {
          class: "tok",
          "data-k": "seen",
          "data-on": "",
          d: rect(cam, store.x + 8, store.y + 9, 12, 7, z, 0.8),
        }) +
        Array.from({ length: LEASE.cells }, (_, i) =>
          el("path", {
            class: "dc",
            "data-dc": i,
            "data-on": i < LEASE.written ? "" : undefined,
            d: rect(
              cam,
              store.x + 8 + (i % 4) * 7.4,
              store.y + 21 + Math.floor(i / 4) * 8,
              6,
              6.4,
              z,
              0.6,
            ),
          }),
        ).join("") +
        el("path", {
          class: "fx-lamp",
          "data-lamp": "",
          d: rect(cam, store.x + store.w - 10, store.y + 10, 4, 2.6, z),
        }),
    }),
  );
  can(scene, 40, 96, 4.5, TOP, 10);
  scatter(scene, [
    [30, 16, "x"],
    [150, 100, "x"],
    [196, 14, "y"],
  ]);
  return figureSvg("lease", scene, W, H, label);
}
