import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { asked, QUORUM_LAYOUT as L, overlap, QUORUM, quorumRoute, written } from "../models/quorum";
import { can, chip, rect } from "../parts";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";
import { bench, entry, scatter, traces } from "./common";
import { TOP } from "./layouts";

const W = 520;

/**
 * Quorums as a board: a coordinator chip and five replica chips. A lit cell on a replica is
 * the newest write; a green lamp is a replica the read asked. Where both meet, the read finds
 * the write.
 */
export function quorumFigure(label: string): BuiltFigure {
  const { board, replica, coord } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 6);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const w = new Set(written(QUORUM.w));
  const r = new Set(asked(QUORUM.r));
  const fresh = overlap(QUORUM.w, QUORUM.r) > 0;
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [150, 100],
    print: (z) =>
      traces(
        cam,
        [
          [
            [33.2, 102],
            [82.8, 102],
          ],
          [
            [82.8, 108],
            [33.2, 108],
          ],
          ...Array.from({ length: QUORUM.n }, (_, i) => quorumRoute(i)),
        ],
        z,
      ) +
      Array.from({ length: QUORUM.n }, (_, i) =>
        el("path", {
          class: "silk both",
          "data-both": i,
          "data-on": w.has(i) && r.has(i) ? "" : undefined,
          d: onFloor(
            cam,
            chamfer(replica.x(i) - 3, replica.y - 3, replica.w + 6, replica.d + 9, 2),
            z,
            true,
          ),
        }),
      ).join("") +
      el("g", { "data-k": "marks" }),
  });
  entry(scene, 4, 97, [102, 108]);
  chip(scene, {
    ...coord,
    z: TOP,
    h: 3,
    cut: 2.5,
    legs: { x0: [102, 108], y0: [...L.legs] },
    mark: true,
    lid: { inset: 6, h: 1.6 },
    print: (z) =>
      el("path", {
        class: "fx-lamp",
        "data-k": "verdict",
        "data-state": fresh ? undefined : "hot",
        d: rect(cam, coord.x + coord.w - 15, coord.y + coord.d - 12, 4, 2.6, z),
      }),
  });
  for (let i = 0; i < QUORUM.n; i++) {
    const x = replica.x(i);
    const cx = x + replica.w / 2;
    scene.part({ "data-k": `replica-${i}` }, (part) =>
      chip(part, {
        x,
        y: replica.y,
        w: replica.w,
        d: replica.d,
        z: TOP,
        h: 3,
        cut: 2.5,
        legs: { y1: [cx - 5, cx, cx + 5] },
        mark: true,
        lid: { inset: 5, h: 1.6 },
        print: (z) =>
          el("path", {
            class: "sram",
            "data-ver": i,
            "data-on": w.has(i) ? "" : undefined,
            d: rect(cam, x + 7, replica.y + 7, 8, 6, z, 0.6),
          }) +
          el("path", {
            class: "fx-lamp",
            "data-read": i,
            "data-state": r.has(i) ? undefined : "idle",
            d: rect(cam, x + 18, replica.y + 8, 3.4, 4, z, 0.4),
          }),
      }),
    );
  }
  can(scene, 196, 72, 4.5, TOP, 10);
  scatter(scene, [
    [10, 70, "x"],
    [140, 80, "x"],
    [60, 124, "x"],
  ]);
  return figureSvg("quorum", scene, W, H, label);
}
