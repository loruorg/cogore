import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { TTL_LAYOUT as L, startAge, TTL } from "../models/ttl";
import { can, chip, rect } from "../parts";
import { el } from "../svg";
import { bench, entry, scatter, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 520;

/**
 * Freshness on a board: a resolver chip with six cached answers. Each row is an age bar that
 * fills toward the TTL and a cell with the address it holds; a hot cell is an old address.
 * The origin chip holds the current address.
 */
export function ttlFigure(label: string): BuiltFigure {
  const { board, resolver: r, origin } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [160, 82],
    print: (z) =>
      traces(
        cam,
        [
          [
            [33.2, L.ask],
            [r.x - 3.2, L.ask],
          ],
          [
            [r.x - 3.2, L.answer],
            [33.2, L.answer],
          ],
          [
            [r.x + r.w + 3.2, L.ask],
            [origin.x - 3.2, L.ask],
          ],
          [
            [origin.x - 3.2, L.answer],
            [r.x + r.w + 3.2, L.answer],
          ],
        ],
        z,
      ) + el("g", { "data-k": "marks" }),
  });
  entry(scene, 4, 44, [L.ask, L.answer]);
  const rowD = (r.d - 12) / TTL.entries;
  chip(scene, {
    ...r,
    z: TOP,
    h: 4,
    cut: 3,
    legs: { x0: [L.ask, L.answer], x1: [L.ask, L.answer] },
    mark: true,
    print: (z) =>
      Array.from({ length: TTL.entries }, (_, k) => {
        const y = r.y + 6 + k * rowD;
        const age = Math.round(startAge(k) * TTL.cells);
        return (
          Array.from({ length: TTL.cells }, (_, c) =>
            el("path", {
              class: "age",
              "data-age": `${k}-${c}`,
              "data-on": c < age ? "" : undefined,
              d: rect(cam, r.x + 6 + c * 5.4, y + 1, 4.2, rowD - 2.6, z, 0.4),
            }),
          ).join("") +
          el("path", {
            class: "addr",
            "data-entry": k,
            d: rect(cam, r.x + r.w - 14, y + 1, 8, rowD - 2.6, z, 0.5),
          })
        );
      }).join(""),
  });
  scene.part({ "data-k": "origin" }, (part) =>
    server(part, {
      ...origin,
      legs: { x0: [L.ask, L.answer], x1: [44, 62] },
    }),
  );
  can(scene, 140, 16, 4.5, TOP, 10);
  scatter(scene, [
    [40, 20, "x"],
    [40, 86, "x"],
    [140, 96, "x"],
  ]);
  return figureSvg("ttl", scene, W, H, label);
}
