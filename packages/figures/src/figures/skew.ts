import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import type { Camera } from "../iso";
import {
  differs,
  featureCell,
  SKEW_LAYOUT as L,
  pointerX,
  SKEW,
  skewRoutes,
  stripCell,
} from "../models/skew";
import { can, chip, rect } from "../parts";
import type { Scene } from "../scene";
import { chamfer } from "../solid";
import { el } from "../svg";
import { bench, scatter, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Training and serving skew on a board: an event source writes to a training store and a
 * serving store, by two write paths or through one change feed (a log strip with a position
 * pointer for each reader). A model chip reads the serving store. The still frame shows two
 * write paths after an outage: four served features differ from training (hot).
 */
export function skewFigure(label: string): BuiltFigure {
  const { board, source, strip, training, serving, model } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const r = skewRoutes();
  const feed = SKEW.start;
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [40, 90],
    print: (z) =>
      traces(cam, [r.toTraining, r.toServing, r.toFeed, r.trainingReader, r.servingReader], z) +
      traces(cam, [r.toModel], z, "tr-thin") +
      el("g", { "data-k": "marks" }),
  });
  chip(scene, {
    ...source,
    z: TOP,
    h: 3,
    cut: 2.5,
    legs: { x1: [L.feed], y0: [L.tap], y1: [L.tap] },
    mark: true,
    lid: { inset: 6, h: 1.6 },
    print: (z) => lamp(cam, source.x + source.w - 12.5, source.y + source.d - 11, z),
  });
  chip(scene, {
    ...strip,
    z: TOP,
    h: 3,
    cut: 2,
    legs: { x0: [L.feed], y0: [L.reader], y1: [L.reader] },
    print: (z) =>
      Array.from({ length: SKEW.cells }, (_, k) => {
        const c = stripCell(k);
        return el("path", {
          class: "logc",
          "data-lc": k,
          "data-on": feed ? "" : undefined,
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.4),
        });
      }).join(""),
  });
  // The readers' saved positions: a gold pointer on each side of the log.
  const at = pointerX(feed ? SKEW.cells - 1 : 0);
  scene.part({ "data-k": "ptr-t" }, (part) =>
    part.solid(chamfer(at, strip.y - 4.8, 4, 3.4, 0.6), TOP, 2.2, { material: "pad" }),
  );
  scene.part({ "data-k": "ptr-s" }, (part) =>
    part.solid(chamfer(at, strip.y + strip.d + 1.4, 4, 3.4, 0.6), TOP, 2.2, { material: "pad" }),
  );
  store(scene, training, "ft", [16, 24], () => false);
  store(scene, serving, "fs", [81, 87, L.look], (f) => !feed && differs(f));
  chip(scene, {
    ...model,
    z: TOP,
    h: 3,
    cut: 2,
    legs: { x1: [L.look] },
    mark: true,
    lid: { inset: 4, h: 1.4 },
    print: (z) => lamp(cam, model.x + 5, model.y + model.d - 8, z),
  });
  can(scene, 104, 100, 4.5, TOP, 10);
  scatter(scene, [
    [60, 12, "x"],
    [120, 38, "x"],
  ]);
  return figureSvg("skew", scene, W, H, label);
}

const lamp = (cam: Camera, x: number, y: number, z: number) =>
  el("path", { class: "fx-lamp", "data-lamp": "", d: rect(cam, x, y, 4, 2.6, z) });

/** A feature store: 16 feature cells, hot where the served value differs from training. */
function store(
  scene: Scene,
  at: { x: number; y: number; w: number; d: number },
  key: string,
  legs: number[],
  hot: (f: number) => boolean,
) {
  const cam = scene.cam;
  chip(scene, {
    ...at,
    z: TOP,
    h: 5,
    cut: 3,
    legs: { x0: legs },
    print: (z) =>
      Array.from({ length: SKEW.features }, (_, f) => {
        const c = featureCell(at, f);
        return el("path", {
          class: "feat",
          [`data-${key}`]: f,
          "data-on": "",
          "data-hot": hot(f) ? "" : undefined,
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.5),
        });
      }).join(""),
  });
}
