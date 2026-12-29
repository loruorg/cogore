import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  INDEX,
  indexLanes,
  INDEX_LAYOUT as L,
  rowCell,
  treePages,
  treePath,
} from "../models/lookup";
import { can, chip, rect } from "../parts";
import { onFloor } from "../solid";
import { el } from "../svg";
import { bench, footprint, scatter, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Indexing on a board: an API, an index package whose top is a small tree of pages, and a
 * table package with 64 row cells for 1,000,000 rows. The still frame is a lookup with the
 * index: the root, one inner page and one leaf light, then one row.
 */
export function indexFigure(label: string): BuiltFigure {
  const { board, api, index: ix, table } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const lanes = indexLanes();
  const tree = treePages();
  const path = treePath(INDEX.target);
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [150, 92],
    print: (z) =>
      traces(cam, [lanes.scan], z) +
      traces(cam, [lanes.look, lanes.fetch], z, "tr") +
      footprint(cam, { ...ix, legs: 1 }, z) +
      el("g", { "data-k": "marks" }),
  });
  scene.part({ "data-k": "api", "data-heat": "", style: "--heat:0.12" }, (part) =>
    server(part, { ...api, legs: { x1: [L.scan], y1: [L.look] } }),
  );
  const page = (p: readonly [number, number], key: string, on: boolean, z: number) =>
    el("path", {
      class: "nd",
      "data-nd": key,
      "data-on": on ? "" : undefined,
      d: rect(cam, p[0] - 3, p[1] - 1.6, 6, 3.2, z, 0.5),
    });
  scene.part({ "data-k": "index" }, (part) =>
    chip(part, {
      ...ix,
      z: TOP,
      h: 4,
      cut: 3,
      legs: { x0: [ix.y + ix.d / 2], x1: [L.enter] },
      mark: true,
      print: (z) =>
        el("path", {
          class: "silk",
          d:
            tree.inner
              .map((p) =>
                onFloor(
                  cam,
                  [
                    [tree.root[0] + 3, tree.root[1]],
                    [p[0] - 3, p[1]],
                  ],
                  z,
                ),
              )
              .join("") +
            tree.leaves
              .map((p, k) => {
                const parent = tree.inner[Math.floor(k / 3)] ?? tree.root;
                return onFloor(
                  cam,
                  [
                    [parent[0] + 3, parent[1]],
                    [p[0] - 3, p[1]],
                  ],
                  z,
                );
              })
              .join(""),
        }) +
        page(tree.root, "root", true, z) +
        tree.inner.map((p, k) => page(p, `i${k}`, k === path.inner, z)).join("") +
        tree.leaves.map((p, k) => page(p, `l${k}`, k === path.leaf, z)).join(""),
    }),
  );
  chip(scene, {
    ...table,
    z: TOP,
    h: 5,
    cut: 3.5,
    legs: { x0: [L.scan, L.enter] },
    mark: true,
    print: (z) =>
      Array.from({ length: INDEX.grid * INDEX.grid }, (_, i) => {
        const c = rowCell(i);
        return el("path", {
          class: "row",
          "data-rw": i,
          "data-hit": i === INDEX.target ? "" : undefined,
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.5),
        });
      }).join(""),
  });
  can(scene, 52, 16, 4.5, TOP, 10);
  scatter(scene, [
    [96, 30, "x"],
    [128, 100, "x"],
    [14, 84, "y"],
  ]);
  return figureSvg("lookup", scene, W, H, label);
}
