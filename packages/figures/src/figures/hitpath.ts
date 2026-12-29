import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  CELLS,
  cellTone,
  HITPATH_DEFAULT,
  HITPATH_SETS,
  type HitSet,
  hitLanes,
  HITPATH_LAYOUT as L,
} from "../models/hitpath";
import { setAttrs, setRef } from "../models/sets";
import { chip, rect } from "../parts";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";
import { bench, entry, scatter, server, TOP, traces } from "./common";

const W = 520;

/** The source: a database or an origin store with a lid, or a GPU with its memory stacks. */
function source(scene: Parameters<typeof chip>[0], kind: HitSet["source"]) {
  const cam = scene.cam;
  const { x, y, w, d } = L.source;
  const legs = { x0: [L.req, L.resp] };
  if (kind === "gpu") {
    chip(scene, {
      x,
      y,
      w,
      d,
      z: TOP,
      h: 3,
      cut: 3,
      material: "plastic",
      legs,
      print: (z) =>
        [0, 1, 2, 3]
          .map((k) =>
            el("path", {
              class: "blk",
              d: rect(cam, x + 5 + (k % 2) * 33, y + 5 + Math.floor(k / 2) * 30, 7, 10, z, 1),
            }),
          )
          .join(""),
    });
    chip(scene, {
      x: x + 15,
      y: y + 13,
      w: 20,
      d: 24,
      z: TOP + 3,
      h: 2.4,
      cut: 2,
      material: "die",
    });
    return;
  }
  chip(scene, {
    x,
    y,
    w,
    d,
    z: TOP,
    h: kind === "origin" ? 7 : 5,
    cut: 3.5,
    legs,
    mark: true,
    lid: { inset: 6, h: 1.6 },
    print: (z) =>
      el("path", {
        class: "silk",
        d: onFloor(cam, chamfer(x + 10, y + 10, w - 20, d - 20, 1.5), z, true),
      }) +
      el("path", {
        class: "fx-lamp",
        "data-lamp": "",
        d: rect(cam, x + w - 13, y + d - 11, 4, 2.6, z),
      }),
  });
}

/**
 * A cache on the read path: a client, an optional edge function, the cache with its key
 * cells, and the source. Lit cells are useful entries; copper cells are entries that waste
 * room (variants of one key, keys of a scan); gray cells say "not found". The still frame is
 * the set's start mode (the fix, unless the page asks for another).
 */
export function hitpathFigure(label: string, input?: unknown): BuiltFigure {
  const ref = setRef(input, HITPATH_SETS, HITPATH_DEFAULT);
  const set = HITPATH_SETS[ref.id] as HitSet;
  const mode = set.modes[ref.mode] ?? set.modes[1];
  const { board, cache, fn } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 9);
  const view = { pad: 8 };
  const H = fitHeight(extremes, W, view);
  const scene = stage(extremes, W, H, view);
  const cam = scene.cam;
  const lanes = hitLanes();
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [12, 80],
    print: (z) =>
      traces(cam, [lanes.toCache, lanes.toSource, lanes.fromSource, lanes.fromCache], z) +
      // The cache footprint: an outline and bare pads, seen when the cache is off the path.
      el("path", {
        class: "silk",
        d: onFloor(cam, chamfer(cache.x - 5, cache.y - 2.5, cache.w + 10, cache.d + 5, 2), z, true),
      }) +
      [L.req, L.resp]
        .flatMap((y) => [
          el("path", { class: "pd-bare", d: rect(cam, cache.x - 3.6, y - 1.2, 4, 2.4, z) }),
          el("path", {
            class: "pd-bare",
            d: rect(cam, cache.x + cache.w - 0.4, y - 1.2, 4, 2.4, z),
          }),
        ])
        .join("") +
      el("g", { "data-k": "marks" }),
  });
  entry(scene, L.entry.x, L.entry.y, [L.req, L.resp]);
  if (set.fn)
    server(scene, {
      x: fn.x,
      y: fn.y,
      w: fn.w,
      d: fn.d,
      legs: { x0: [L.req, L.resp], x1: [L.req, L.resp] },
      lid: false,
    });
  const cells = (z: number) => {
    const gap = 1.2;
    const x0 = cache.x + 6;
    const y0 = cache.y + 6;
    const cw = (cache.w - 12 - gap * (cache.cols - 1)) / cache.cols;
    const cd = (cache.d - 12 - gap * (cache.rows - 1)) / cache.rows;
    let text = "";
    for (let i = 0; i < CELLS; i++) {
      const c = i % cache.cols;
      const r = Math.floor(i / cache.cols);
      const tone = cellTone(mode, i);
      text += el("path", {
        class: "kc",
        "data-kc": i,
        "data-on": tone === "on" ? "" : undefined,
        "data-dup": tone === "dup" ? "" : undefined,
        "data-neg": tone === "neg" ? "" : undefined,
        d: rect(cam, x0 + c * (cw + gap), y0 + r * (cd + gap), cw, cd, z, 0.5),
      });
    }
    return text;
  };
  scene.part({ "data-k": "cache", style: mode.cache ? undefined : "display:none" }, (part) =>
    chip(part, {
      x: cache.x,
      y: cache.y,
      w: cache.w,
      d: cache.d,
      z: TOP,
      h: 3.5,
      cut: 3,
      legs: { x0: [L.req, L.resp], x1: [L.req, L.resp] },
      mark: true,
      print: cells,
    }),
  );
  scene.part(
    {
      "data-k": "source",
      "data-heat": "",
      style: `--heat:${(Math.round(Math.min(1, mode.load) * 25) / 25).toFixed(2)}`,
    },
    (part) => source(part, set.source),
  );
  scatter(scene, [
    [40, 92, "x"],
    [150, 98, "x"],
    [160, 12, "y"],
  ]);
  return figureSvg("hitpath", scene, W, H, label, scene.render(), "", setAttrs(ref));
}
