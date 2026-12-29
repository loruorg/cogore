import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  callCell,
  TAIL_LAYOUT as L,
  laneRoute,
  slowPage,
  stillSlow,
  TAIL,
  tail,
} from "../models/tail";
import { can, chip, rect } from "../parts";
import { el } from "../svg";
import { bench, entry, scatter, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Latency on a board: a page server fans out to a service package with 100 call slots, one
 * lit cell per call of the page. Answered calls are copper; a slow call stays hot, and the
 * page waits for it. A recorder keeps the last 20 pages: hot for a page that waited.
 */
export function tailFigure(label: string): BuiltFigure {
  const { board, page, bank, recorder } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const start = tail(TAIL.start);
  const mid = page.x + page.w / 2 - 2;
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [160, 80],
    print: (z) =>
      traces(
        cam,
        [
          [
            [33.2, L.ask],
            [page.x - 3.2, L.ask],
          ],
          [
            [page.x - 3.2, L.answer],
            [33.2, L.answer],
          ],
          [
            [mid, page.y + page.d + 3.2],
            [mid, recorder.y - 3.2],
          ],
        ],
        z,
      ) +
      traces(
        cam,
        Array.from({ length: L.lanes }, (_, k) => laneRoute(k)),
        z,
        "tr-thin",
      ) +
      el("g", { "data-k": "marks" }),
  });
  entry(scene, 4, 34, [L.ask, L.answer]);
  scene.part({ "data-k": "page" }, (part) =>
    server(part, {
      ...page,
      legs: {
        x0: [L.ask, L.answer],
        x1: Array.from({ length: L.lanes }, (_, k) => page.y + 6 + k * 6),
      },
    }),
  );
  // The service: one cell per call slot. The static frame is a page of 20 calls that waits
  // for its one slow call.
  chip(scene, {
    ...bank,
    z: TOP,
    h: 4,
    cut: 3.5,
    legs: { x0: Array.from({ length: L.lanes }, (_, k) => laneRoute(k).at(-1)?.[1] ?? 0) },
    mark: true,
    print: (z) =>
      Array.from({ length: TAIL.grid * TAIL.grid }, (_, i) => {
        const c = callCell(i);
        const used = i < start.calls;
        const slow = i === stillSlow(start.calls);
        return el("path", {
          class: "call",
          "data-call": i,
          "data-done": used && !slow ? "" : undefined,
          "data-slow": slow ? "" : undefined,
          d: rect(cam, c.x, c.y, c.size, c.size, z, 0.6),
        });
      }).join(""),
  });
  // The recorder: the last 20 pages, two rows of ten.
  chip(scene, {
    ...recorder,
    z: TOP,
    h: 3,
    cut: 2,
    legs: { y0: [mid] },
    print: (z) =>
      Array.from({ length: TAIL.pages }, (_, k) => {
        const col = k % 10;
        const row = Math.floor(k / 10);
        const slow = slowPage(k, start.slowPages);
        return el("path", {
          class: "pg",
          "data-pg": k,
          "data-on": slow ? undefined : "",
          "data-slow": slow ? "" : undefined,
          d: rect(cam, recorder.x + 4 + col * 5.3, recorder.y + 3.4 + row * 5.8, 4.3, 4.8, z, 0.5),
        });
      }).join(""),
  });
  can(scene, 112, 88, 4.5, TOP, 10);
  scatter(scene, [
    [96, 10, "x"],
    [200, 24, "y"],
    [16, 62, "y"],
  ]);
  return figureSvg("tail", scene, W, H, label);
}
