import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { setAttrs, setRef } from "../models/sets";
import {
  SPREAD_LAYOUT as L,
  placeRoute,
  placeY,
  queueLit,
  ROWS,
  SPREAD_DEFAULT,
  SPREAD_SETS,
  type SpreadSet,
  use,
} from "../models/spread";
import { chip, queueStrip, rect } from "../parts";
import type { Scene } from "../scene";
import { el } from "../svg";
import { bench, entry, scatter, server, TOP, traces } from "./common";
import { cellGrid } from "./kit4";

const W = 520;
const SEGMENTS = 8;

const heatStyle = (value: number) =>
  `--heat:${(Math.round(Math.min(1, Math.max(0, value)) * 25) / 25).toFixed(2)}`;

/** Queue segments lit on a strip: the first `lit` of them. */
const litStrip = (strip: string, lit: number) =>
  strip.replace(/data-i="(\d+)"/g, (whole, i) => (Number(i) < lit ? `${whole} data-on=""` : whole));

/** One place in the column: a store, a cache, a server or a whole cell, with its queue strip. */
function place(scene: Scene, set: SpreadSet, i: number, y: number, lit: number) {
  const cam = scene.cam;
  const { x, w, d } = L.place;
  const y0 = y - d / 2;
  const strip = litStrip(
    queueStrip(cam, {
      x: x + 4,
      w: w - 8,
      face: y0 + d,
      z: TOP + 1,
      h: 2.2,
      count: SEGMENTS,
      key: `p${i}`,
    }),
    lit,
  );
  const legs = { x0: [y] };
  const lamp = (z: number) =>
    el("path", {
      class: "fx-lamp",
      "data-lamp": "",
      d: rect(cam, x + w - 8, y0 + d - 6, 4, 2.6, z),
    });
  if (set.place === "cache") {
    chip(scene, {
      x,
      y: y0,
      w,
      d,
      z: TOP,
      h: 3.5,
      cut: 2.5,
      legs,
      mark: true,
      side: strip,
      print: (z) =>
        cellGrid(cam, { x: x + 8, y: y0 + 3, w: w - 18, d: d - 6, cols: 5, rows: 2, z }, "sram") +
        lamp(z),
    });
    return;
  }
  if (set.place === "cell") {
    // A cell is a whole path: a small API and a small store on one plate.
    chip(scene, {
      x,
      y: y0,
      w,
      d,
      z: TOP,
      h: 2,
      cut: 2.5,
      material: "plastic",
      legs,
      side: strip,
      print: lamp,
    });
    chip(scene, { x: x + 5, y: y0 + 4, w: 14, d: d - 8, z: TOP + 2, h: 3, cut: 1.5, mark: true });
    chip(scene, {
      x: x + 23,
      y: y0 + 4,
      w: 14,
      d: d - 8,
      z: TOP + 2,
      h: 3,
      cut: 1.5,
      lid: { inset: 2, h: 1 },
    });
    return;
  }
  chip(scene, {
    x,
    y: y0,
    w,
    d,
    z: TOP,
    h: set.place === "db" ? 5 : 4,
    cut: 3,
    legs,
    mark: true,
    side: strip,
    ...(set.place === "db" ? { lid: { inset: 4, h: 1.4 } } : {}),
    print: lamp,
  });
}

/**
 * Work spread over places with a limit. "bins": a router fans requests out to a column of
 * shards, cache owners, backends or cells; a place over its limit heats and its queue strip
 * fills; a place that is down turns gray. "rows": every write goes to one database, and the
 * row cells show where the writes land. The still frame is the set's start mode.
 */
export function spreadFigure(label: string, input?: unknown): BuiltFigure {
  const ref = setRef(input, SPREAD_SETS, SPREAD_DEFAULT);
  const set = SPREAD_SETS[ref.id] as SpreadSet;
  const mode =
    set.modes[ref.mode] ?? (set.modes[set.modes.length - 1] as SpreadSet["modes"][number]);
  const { board, router, db } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 9);
  const view = { pad: 8 };
  const H = fitHeight(extremes, W, view);
  const scene = stage(extremes, W, H, view);
  const cam = scene.cam;
  const n = set.layout === "bins" ? mode.loads.length : 0;
  const x0 = L.entry.x + L.entry.w + 3.2;
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [12, board.d - 26],
    print: (z) =>
      (set.layout === "rows"
        ? traces(
            cam,
            [
              [
                [x0, L.lane],
                [db.x - 3.2, L.lane],
              ],
            ],
            z,
          )
        : traces(
            cam,
            [
              [
                [x0, L.lane],
                [router.x - 3.2, L.lane],
              ],
              ...Array.from({ length: n }, (_, i) => placeRoute(i, n)),
            ],
            z,
          )) + el("g", { "data-k": "marks" }),
  });
  entry(scene, L.entry.x, L.entry.y, [L.lane]);
  if (set.layout === "rows") {
    const busiest = Math.max(...mode.loads);
    const lit = queueLit(use(set, busiest));
    scene.part({ "data-k": "db", "data-heat": "", style: heatStyle(use(set, busiest)) }, (part) =>
      chip(part, {
        x: db.x,
        y: db.y,
        w: db.w,
        d: db.d,
        z: TOP,
        h: 5,
        cut: 4,
        legs: { x0: [L.lane] },
        mark: true,
        side: litStrip(
          queueStrip(cam, {
            x: db.x + 8,
            w: db.w - 16,
            face: db.y + db.d,
            z: TOP + 1,
            h: 2.6,
            count: SEGMENTS,
            key: "db",
          }),
          lit,
        ),
        print: (z) =>
          cellGrid(
            cam,
            { x: db.x + 8, y: db.y + 8, w: db.w - 16, d: db.d - 16, cols: 8, rows: 8, z },
            "rc",
            "data-rc",
          ).replace(/data-rc="(\d+)"/g, (whole, i) =>
            use(set, mode.loads[Number(i)] ?? 0) > 1 ? `${whole} data-hot=""` : whole,
          ),
      }),
    );
  } else {
    scene.part({ "data-k": "router" }, (part) =>
      server(part, {
        x: router.x,
        y: router.y,
        w: router.w,
        d: router.d,
        legs: { x0: [L.lane], x1: [L.lane] },
        lid: set.place !== "cache",
        ...(set.place === "cache"
          ? {
              // Local copies of the hot key, lit when the readers keep them.
              print: (z: number) =>
                cellGrid(
                  cam,
                  { x: router.x + 6, y: router.y + 6, w: 18, d: 14, cols: 3, rows: 2, z },
                  "kc",
                ).replace(
                  /class="kc"/g,
                  mode.local ? 'class="kc" data-local data-on=""' : 'class="kc" data-local',
                ),
            }
          : {}),
      }),
    );
    for (let i = 0; i < n; i++) {
      const value = use(set, mode.loads[i] ?? 0, i);
      const down = mode.down?.includes(i) ?? false;
      scene.part(
        {
          "data-k": `place-${i}`,
          "data-heat": "",
          "data-state": down ? "failed" : undefined,
          style: heatStyle(down ? 0 : value),
        },
        (part) => place(part, set, i, placeY(i, n), down ? 0 : queueLit(value)),
      );
    }
  }
  scatter(scene, [
    [40, 110, "x"],
    [112, 14, "y"],
  ]);
  return figureSvg("spread", scene, W, H, label, scene.render(), "", setAttrs(ref));
}

export { ROWS };
