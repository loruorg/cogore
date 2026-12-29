import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  BATCH,
  batch,
  blockCell,
  inRoute,
  BATCH_LAYOUT as L,
  outRoute,
  workerX,
} from "../models/batch";
import { can, chip, rect } from "../parts";
import type { Scene } from "../scene";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";
import { bench, scatter, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * A batch job on a board: a source store holds 1 TB as 40 blocks, up to eight workers in
 * sockets each send blocks through their network card, and a sink store fills. The still
 * frame is the end of the job with two workers: the source is empty, the sink is full.
 */
export function batchFigure(label: string): BuiltFigure {
  const { board, source, sink, worker, card } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const start = batch(BATCH.start);
  const sockets = Array.from({ length: BATCH.sockets }, (_, i) => i);
  const centers = sockets.map(workerX);
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [8, 44],
    print: (z) =>
      traces(cam, [...sockets.map(inRoute), ...sockets.map(outRoute)], z, "tr-thin") +
      // Sockets: a silk outline and two bare pads where a worker lands.
      el("path", {
        class: "silk",
        d: centers
          .map((x) =>
            onFloor(
              cam,
              chamfer(x - worker.w / 2 - 2, worker.y - 4.6, worker.w + 4, worker.d + 9.2, 1.5),
              z,
              true,
            ),
          )
          .join(""),
      }) +
      centers
        .map(
          (x) =>
            el("path", { class: "pd-bare", d: rect(cam, x - 1.2, worker.y - 3.6, 2.4, 4, z) }) +
            el("path", {
              class: "pd-bare",
              d: rect(cam, x - 1.2, worker.y + worker.d - 0.4, 2.4, 4, z),
            }),
        )
        .join("") +
      el("g", { "data-k": "marks" }),
  });
  store(scene, source, "src", false, { y1: centers });
  store(scene, sink, "dst", true, { y0: centers });
  // Every socket has its worker; the ones past the count wait off the board.
  sockets.forEach((i) => {
    const x = (centers[i] as number) - worker.w / 2;
    scene.part(
      {
        "data-k": `worker-${i}`,
        "data-heat": "",
        style: i < start.workers ? undefined : "display:none",
      },
      (part) => {
        chip(part, {
          x,
          y: worker.y,
          w: worker.w,
          d: worker.d,
          z: TOP,
          h: 3,
          cut: 1.5,
          legs: { y0: [centers[i] as number], y1: [centers[i] as number] },
          mark: true,
        });
        // The network card: a metal block at the front, the only way out for its data.
        const cx = x + (worker.w - card.w) / 2;
        const cy = worker.y + worker.d - card.d - 2;
        part.solid(chamfer(cx, cy, card.w, card.d, 0.8), TOP + 3, card.h, {
          material: "metal",
          onTop: el("path", {
            class: "fx-lamp",
            "data-lamp": "",
            "data-state": "idle",
            d: rect(cam, cx + 1.5, cy + 1.6, 2.4, 3.4, TOP + 3 + card.h),
          }),
        });
      },
    );
  });
  can(scene, 26, 22, 5, TOP, 11);
  scatter(scene, [
    [16, 80, "y"],
    [30, 86, "x"],
  ]);
  return figureSvg("batch", scene, W, H, label);
}

/** A store package with its 40 block cells: the still frame has the source empty, the sink full. */
function store(
  scene: Scene,
  at: { x: number; y: number; w: number; d: number },
  key: string,
  full: boolean,
  legs: { y0?: number[]; y1?: number[] },
) {
  const cam = scene.cam;
  chip(scene, {
    ...at,
    z: TOP,
    h: 5,
    cut: 3,
    legs,
    print: (z) =>
      Array.from({ length: BATCH.blocks }, (_, i) => {
        const c = blockCell(at, i);
        return el("path", {
          class: "piece",
          [`data-${key}`]: i,
          "data-on": full ? "" : undefined,
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.5),
        });
      }).join(""),
  });
}
