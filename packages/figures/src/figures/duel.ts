import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { DUEL, duel, duelLane, DUEL_LAYOUT as L } from "../models/duel";
import { chip, rect } from "../parts";
import type { Scene } from "../scene";
import { onFloor } from "../solid";
import { el } from "../svg";
import { bench, entry, server, TOP, traces } from "./common";

const W = 520;

/** Score strip cells of row r: lit to the score, gold for the winner. */
export function stripCells(cam: Scene["cam"], r: number, score: number, win: boolean, z: number) {
  const { strip, rows } = L;
  const y = (rows[r] ?? 0) + (strip.cells * strip.pitch) / 2;
  let text = "";
  for (let k = 0; k < strip.cells; k++)
    text += el("path", {
      class: "sc",
      "data-sc": `${r}-${k}`,
      "data-on": k < Math.round(score / 100) ? "" : undefined,
      "data-win": win && k < Math.round(score / 100) ? "" : undefined,
      d: rect(cam, strip.x, y - (k + 1) * strip.pitch + 0.4, strip.w, strip.pitch - 0.8, z, 0.3),
    });
  return text;
}

function store(scene: Scene, x: number, y: number, w: number, d: number) {
  chip(scene, {
    x,
    y: y - d / 2,
    w,
    d,
    z: TOP,
    h: 5,
    cut: 3,
    legs: { x0: [y] },
    mark: true,
    lid: { inset: 4, h: 1.4 },
    print: (z) =>
      el("path", {
        class: "fx-lamp",
        "data-lamp": "",
        d: rect(scene.cam, x + w - 9, y + d / 2 - 7, 4, 2.6, z),
      }),
  });
}

function cache(scene: Scene, y: number) {
  const { x, w, d } = L.cache;
  chip(scene, {
    x,
    y: y - d / 2,
    w,
    d,
    z: TOP,
    h: 3.5,
    cut: 2.5,
    legs: { x0: [y], x1: [y] },
    mark: true,
    print: (z) =>
      [0, 1, 2, 3, 4, 5]
        .map((k) =>
          el("path", {
            class: "sram",
            d: rect(
              scene.cam,
              x + 5 + (k % 3) * 5,
              y - d / 2 + 4 + Math.floor(k / 3) * 7,
              4,
              5.5,
              z,
              0.3,
            ),
          }),
        )
        .join(""),
  });
}

/**
 * A duel on one bench: one connector sends the same requests to two boards. Board A has an
 * API, a cache and a database. Board B changes with the mode: no cache (its database
 * overloads and the run fails), a spare replica, or a smaller database. A strip at the end of
 * each row shows its score in tenths of 1,000; the winner's strip is gold.
 */
export function duelFigure(label: string): BuiltFigure {
  const mode: number = DUEL.start;
  const result = duel(mode);
  const { board, rows } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 9);
  const view = { pad: 8 };
  const H = fitHeight(extremes, W, view);
  const scene = stage(extremes, W, H, view);
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [12, board.d - 26],
    print: (z) =>
      traces(scene.cam, [duelLane(0), duelLane(1)], z) +
      // The line between the two boards of the duel.
      el("path", {
        class: "silk",
        d: onFloor(
          scene.cam,
          [
            [60, board.d / 2],
            [board.w - 8, board.d / 2],
          ],
          z,
        ),
      }) +
      stripCells(scene.cam, 0, result.a, result.winner === "a", z) +
      el(
        "g",
        { "data-k": "strip-b" },
        stripCells(scene.cam, 1, result.b, result.winner === "b", z),
      ) +
      el("g", { "data-k": "marks" }),
  });
  entry(scene, L.entry.x, L.entry.y, [L.entry.y + L.entry.d / 2]);
  rows.forEach((y, r) => {
    server(scene, {
      x: L.api.x,
      y: y - L.api.d / 2,
      w: L.api.w,
      d: L.api.d,
      legs: { x0: [y], x1: [y] },
    });
    if (r === 0) {
      cache(scene, y);
      scene.part({ "data-k": "db-a" }, (part) => store(part, L.db.x, y, L.db.w, L.db.d));
      return;
    }
    scene.part({ "data-k": "cache-b", style: mode === 0 ? "display:none" : undefined }, (part) =>
      cache(part, y),
    );
    scene.part(
      {
        "data-k": "db-b",
        "data-heat": "",
        style: `--heat:${mode === 0 ? "1.00" : "0.00"}${mode === 2 ? ";display:none" : ""}`,
      },
      (part) => store(part, L.db.x, y, L.db.w, L.db.d),
    );
    scene.part(
      {
        "data-k": "small-b",
        "data-heat": "",
        style: `--heat:0.24${mode === 2 ? "" : ";display:none"}`,
      },
      (part) => store(part, L.small.x, y, L.small.w, L.small.d),
    );
    scene.part({ "data-k": "spare-b", style: mode === 1 ? undefined : "display:none" }, (part) =>
      chip(part, {
        x: L.spare.x,
        y: y + L.spare.dy - L.spare.d / 2 + 4,
        w: L.spare.w,
        d: L.spare.d,
        z: TOP,
        h: 4,
        cut: 2.5,
        mark: true,
        lid: { inset: 3, h: 1.2 },
      }),
    );
  });
  return figureSvg("duel", scene, W, H, label, scene.render(), "", { "data-mode": mode });
}
