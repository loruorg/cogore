import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { fileCell, STREAMS_LAYOUT as L, laneAt, STREAMS, streams } from "../models/streams";
import { can, chip, rect, trace } from "../parts";
import { el } from "../svg";
import { bench, scatter } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Transport on a board: a browser package with 30 file cells, a server package, and six
 * connection lanes between them. An open connection is copper with a lit lamp at each end; a
 * closed one is dim. The still frame is the end of a page load over HTTP/1.1: six open
 * connections and all 30 files.
 */
export function streamsFigure(label: string): BuiltFigure {
  const { board, browser, server, duct } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const model = streams(STREAMS.start);
  const lanes = Array.from({ length: STREAMS.lanes }, (_, k) => k);
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [80, 84],
    print: (z) =>
      lanes
        .map((k) =>
          el("path", {
            class: k < model.connections ? "tr" : "tr lane-off",
            "data-conn": k,
            d: trace(
              cam,
              [
                [duct.x0, laneAt(k)],
                [duct.x1, laneAt(k)],
              ],
              z,
            ),
          }),
        )
        .join("") + el("g", { "data-k": "marks" }),
  });
  const lamps = (x: number, z: number) =>
    lanes
      .map((k) =>
        el("path", {
          class: "fx-lamp",
          "data-open": k,
          "data-state": k < model.connections ? undefined : "idle",
          d: rect(cam, x, laneAt(k) - 1.3, 2.6, 2.6, z, 0.3),
        }),
      )
      .join("");
  chip(scene, {
    ...browser,
    z: TOP,
    h: 4,
    cut: 3,
    legs: { x1: lanes.map(laneAt) },
    mark: true,
    print: (z) =>
      Array.from({ length: STREAMS.files }, (_, i) => {
        const c = fileCell(i);
        return el("path", {
          class: "fc",
          "data-file": i,
          "data-on": "",
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.4),
        });
      }).join("") + lamps(browser.x + browser.w - 6, z),
  });
  chip(scene, {
    ...server,
    z: TOP,
    h: 4,
    cut: 3,
    legs: { x0: lanes.map(laneAt) },
    mark: true,
    print: (z) =>
      lamps(server.x + 4, z) +
      el("path", {
        class: "silk",
        d: rect(cam, server.x + 12, server.y + 8, server.w - 20, server.d - 16, z, 2),
      }),
  });
  can(scene, 110, 14, 4.5, TOP, 10);
  scatter(scene, [
    [24, 90, "x"],
    [140, 90, "x"],
    [206, 12, "y"],
  ]);
  return figureSvg("streams", scene, W, H, label);
}
