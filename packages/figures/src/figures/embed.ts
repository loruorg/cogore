import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  cardIn,
  cardOut,
  cardY,
  EMBED,
  embed,
  embedHeat,
  EMBED_LAYOUT as L,
  storeCell,
} from "../models/embed";
import { can, chip, rect } from "../parts";
import type { Scene } from "../scene";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";
import { bench, scatter, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Distributed compute on a board: a job queue of 10,000,000 items (20 cells), up to four L4
 * GPU cards (a die and its memory on each) and a result store. The still frame is the end of
 * the job with two cards at batch 64: the queue is empty, the store is full.
 */
export function embedFigure(label: string): BuiltFigure {
  const { board, queue, store, card } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const start = embed(EMBED.start, EMBED.batch);
  const slots = Array.from({ length: EMBED.slots }, (_, i) => i);
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [140, 92],
    print: (z) =>
      traces(cam, [...slots.map(cardIn), ...slots.map(cardOut)], z, "tr-thin") +
      // Card sockets: a silk outline and a bare pad on each side.
      el("path", {
        class: "silk",
        d: slots
          .map((i) =>
            onFloor(
              cam,
              chamfer(card.x - 4.6, cardY(i) - card.d / 2 - 1.5, card.w + 9.2, card.d + 3, 1.5),
              z,
              true,
            ),
          )
          .join(""),
      }) +
      slots
        .map(
          (i) =>
            el("path", {
              class: "pd-bare",
              d: rect(cam, card.x - 3.6, cardY(i) - 1.2, 4, 2.4, z),
            }) +
            el("path", {
              class: "pd-bare",
              d: rect(cam, card.x + card.w - 0.4, cardY(i) - 1.2, 4, 2.4, z),
            }),
        )
        .join("") +
      el("g", { "data-k": "marks" }),
  });
  cells(scene, queue, "eq", false, { x1: [...L.legs] });
  cells(scene, store, "es", true, { x0: [...L.legs] });
  // Every slot has its card; the ones past the count wait off the board.
  for (const i of slots) {
    const y = cardY(i) - card.d / 2;
    scene.part(
      {
        "data-k": `card-${i}`,
        "data-heat": "",
        style: `--heat:${embedHeat(start.busy)}${i < start.gpus ? "" : ";display:none"}`,
      },
      (part) => {
        chip(part, {
          x: card.x,
          y,
          w: card.w,
          d: card.d,
          z: TOP,
          h: 2,
          cut: 1.5,
          material: "plastic",
          legs: { x0: [cardY(i)], x1: [cardY(i)] },
        });
        // The GPU die in the middle, its memory chips on both sides.
        part.solid(chamfer(card.x + 12, y + 5, 12, 10, 1), TOP + 2, 1.8, { material: "die" });
        for (const [mx, my] of [
          [card.x + 4, y + 3],
          [card.x + 4, y + 11],
          [card.x + 27, y + 3],
          [card.x + 27, y + 11],
        ] as const)
          part.solid(chamfer(mx, my, 5, 6, 0.6), TOP + 2, 1.2, { material: "chip" });
      },
    );
  }
  can(scene, 66, 100, 4.5, TOP, 10);
  scatter(scene, [
    [150, 8, "x"],
    [60, 10, "x"],
    [196, 96, "x"],
  ]);
  return figureSvg("embed", scene, W, H, label);
}

/** The queue or the result store: 20 cells; the still frame has the queue empty, the store full. */
function cells(
  scene: Scene,
  at: { x: number; y: number; w: number; d: number },
  key: string,
  full: boolean,
  legs: { x0?: number[]; x1?: number[] },
) {
  const cam = scene.cam;
  chip(scene, {
    ...at,
    z: TOP,
    h: 5,
    cut: 3,
    legs,
    print: (z) =>
      Array.from({ length: EMBED.cells }, (_, k) => {
        const c = storeCell(at, k);
        return el("path", {
          class: "itm",
          [`data-${key}`]: k,
          "data-on": full ? "" : undefined,
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.5),
        });
      }).join(""),
  });
}
