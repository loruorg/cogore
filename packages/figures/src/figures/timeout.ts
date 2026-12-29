import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { TIMEOUT_LAYOUT as L, TIMEOUT, timeout, workerCell } from "../models/timeout";
import { can, chip, rect } from "../parts";
import { el } from "../svg";
import { bench, entry, scatter, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Deadlines on a board: a service package with 64 worker cells and a remote API. The static
 * frame is the middle of a fault: the API hangs, every call holds its worker until the
 * timeout, and with the default timeout the whole pool waits (hot cells).
 */
export function timeoutFigure(label: string): BuiltFigure {
  const { board, service: s, api } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const start = timeout(TIMEOUT.start);
  const other = start.other;
  const lane = (x0: number, x1: number, y: number) =>
    [
      [x0, y],
      [x1, y],
    ] as [number, number][];
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [150, 78],
    print: (z) =>
      traces(
        cam,
        [
          lane(33.2, s.x - 3.2, L.ask),
          lane(33.2, s.x - 3.2, L.answer),
          lane(s.x + s.w + 3.2, api.x - 3.2, L.call),
          lane(s.x + s.w + 3.2, api.x - 3.2, L.back),
        ],
        z,
      ) + el("g", { "data-k": "marks" }),
  });
  entry(scene, 4, 36, [L.ask, L.answer]);
  scene.part({ "data-k": "service" }, (part) =>
    chip(part, {
      ...s,
      z: TOP,
      h: 4,
      cut: 3.5,
      legs: { x0: [L.ask, L.answer], x1: [L.call, L.back] },
      mark: true,
      print: (z) =>
        Array.from({ length: TIMEOUT.pool }, (_, i) => {
          const c = workerCell(i);
          return el("path", {
            class: "wk",
            "data-wk": i,
            "data-on": i < other ? "" : undefined,
            "data-slow": i >= other && i < start.held ? "" : undefined,
            d: rect(cam, c.x, c.y, c.size, c.size, z, 0.6),
          });
        }).join("") +
        el("path", {
          class: "fx-lamp",
          "data-lamp": "",
          "data-state": start.full ? "hot" : undefined,
          d: rect(cam, s.x + s.w - 9, s.y + s.d - 5, 4, 2.4, z),
        }),
    }),
  );
  scene.part({ "data-k": "api", "data-state": "failed" }, (part) =>
    server(part, { ...api, legs: { x0: [L.call, L.back], x1: [44, 54] } }),
  );
  can(scene, 136, 92, 4.5, TOP, 10);
  scatter(scene, [
    [36, 14, "x"],
    [130, 10, "x"],
    [206, 84, "y"],
  ]);
  return figureSvg("timeout", scene, W, H, label);
}
