import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  DOCS,
  docsLanes,
  DOCS_LAYOUT as L,
  PAGES,
  pageCell,
  region,
  tableFrame,
} from "../models/docs";
import { can, chip, rect } from "../parts";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";
import { bench, scatter, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Data models on a board: an API chip reads products from a storage package whose top shows
 * its disk pages. In tables mode the pages form three tables (products, attributes, prices)
 * in silk frames; in documents mode each page holds one product's document.
 */
export function docsFigure(label: string): BuiltFigure {
  const { board, api, store } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const lanes = docsLanes();
  const documents = DOCS.start;
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [12, 80],
    print: (z) =>
      traces(cam, [lanes.read, lanes.back, lanes.write], z) + el("g", { "data-k": "marks" }),
  });
  scene.part({ "data-k": "api" }, (part) =>
    server(part, { ...api, legs: { x0: [], x1: [L.read, L.back, L.write] } }),
  );
  chip(scene, {
    ...store,
    z: TOP,
    h: 5,
    cut: 3,
    legs: { x0: [L.read, L.back, L.write] },
    print: (z) =>
      Array.from({ length: 3 }, (_, t) => {
        const f = tableFrame(t);
        return el("path", {
          class: "silk frm",
          "data-fr": t,
          "data-off": documents ? "" : undefined,
          d: onFloor(cam, chamfer(f.x, f.y, f.w, f.d, 1), z, true),
        });
      }).join("") +
      Array.from({ length: PAGES }, (_, k) => {
        const c = pageCell(k);
        return el("path", {
          class: "dpage",
          "data-page": k,
          "data-r": documents ? "d" : region(k),
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.8),
        });
      }).join(""),
  });
  can(scene, 76, 16, 4.5, TOP, 10);
  scatter(scene, [
    [204, 30, "y"],
    [204, 66, "y"],
    [70, 92, "x"],
  ]);
  return figureSvg("docs", scene, W, H, label);
}
