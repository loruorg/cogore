import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  barHeight,
  columns,
  columnX,
  RANKS_LAYOUT as L,
  padPlans,
  RANKS,
  slabs,
  yourColumn,
} from "../models/ranks";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";
import { bench, TOP } from "./common";

const W = 520;

/** The pads of a score as one path each: gold when equal scores share them. */
export function padsSvg(cam: Parameters<typeof onFloor>[0], score: number, z: number): string {
  return padPlans(score)
    .map((pad) =>
      el("path", { class: pad.shared ? "pd" : "pd-bare", d: onFloor(cam, pad.plan, z, true) }),
    )
    .join("");
}

/**
 * Ranks as a row of bars on a board, best first. The reader's bar is a stack of copper slabs,
 * one per 20 points. Bars with equal scores stand on one gold pad: they share a rank. The
 * still frame is the start score.
 */
export function ranksFigure(label: string): BuiltFigure {
  const list = columns(RANKS.start);
  const you = yourColumn(RANKS.start);
  const extremes = corners(0, 0, L.board.w, L.board.d, 0, TOP + barHeight(RANKS.max) + 2);
  const view = { pad: 8, elevation: 34 };
  const H = fitHeight(extremes, W, view);
  const scene = stage(extremes, W, H, view);
  const cam = scene.cam;
  bench(scene, {
    w: L.board.w,
    d: L.board.d,
    label: [12, L.board.d - 24],
    print: (z) =>
      el("path", {
        class: "silk",
        d: onFloor(
          cam,
          chamfer(L.x0 - 5, L.y - 5, columnX(list.length - 1) + L.bar + 10 - L.x0, L.depth + 10, 2),
          z,
          true,
        ),
      }) + el("g", { "data-k": "pads" }, padsSvg(cam, RANKS.start, z)),
  });
  const plan = (k: number) => chamfer(columnX(k), L.y, L.bar, L.depth, 1.5);
  list.forEach((value, k) => {
    if (k === you) {
      // The reader's bar: one slab per 20 points, so the live code shows or hides slabs.
      const per = RANKS.slab * RANKS.scale;
      const shown = slabs(value);
      scene.part({ "data-k": "you", class: "you", "data-col": k }, (part) => {
        for (let s = 0; s < slabs(RANKS.max); s++)
          part.solid(plan(k), TOP + s * per, per, {
            material: "copper",
            attrs: { "data-slab": s, ...(s < shown ? {} : { style: "display:none" }) },
          });
      });
      return;
    }
    scene.part({ "data-k": "bar", "data-col": k }, (part) =>
      part.solid(plan(k), TOP, barHeight(value), { material: "metal" }),
    );
  });
  return figureSvg("ranks", scene, W, H, label);
}
