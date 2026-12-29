import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { DEDUPE, dedupe, DEDUPE_LAYOUT as L } from "../models/dedupe";
import { can, chip, rect } from "../parts";
import { el } from "../svg";
import { bench, scatter, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/** Ledger cells: one per applied payment, four by four. */
export const LEDGER_CELLS = 16;

/**
 * Idempotency on a board: a queue chip delivers payment messages to a consumer; a store of
 * seen IDs sits between the consumer and the ledger. Lit store cells are IDs seen once; lit
 * ledger cells are payments applied, a hot cell is a payment charged twice.
 */
export function dedupeFigure(label: string): BuiltFigure {
  const { board, queue, consumer, store, ledger } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const end = dedupe(DEDUPE.start);
  const lane = (x0: number, x1: number, y: number) =>
    [
      [x0, y],
      [x1, y],
    ] as [number, number][];
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [10, 80],
    print: (z) =>
      traces(
        cam,
        [
          lane(queue.x + queue.w + 3.2, consumer.x - 3.2, L.go),
          lane(consumer.x - 3.2, queue.x + queue.w + 3.2, L.back),
          lane(consumer.x + consumer.w + 3.2, store.x - 3.2, L.go),
          lane(store.x - 3.2, consumer.x + consumer.w + 3.2, L.back),
          lane(store.x + store.w + 3.2, ledger.x - 3.2, L.go),
        ],
        z,
      ) + el("g", { "data-k": "marks" }),
  });
  chip(scene, {
    ...queue,
    z: TOP,
    h: 4,
    cut: 2.5,
    legs: { x1: [L.go, L.back] },
    mark: true,
    print: (z) =>
      Array.from({ length: 6 }, (_, i) =>
        el("path", {
          class: "seg",
          d: rect(cam, queue.x + 6 + i * 4.6, queue.y + 8, 3.4, queue.d - 16, z, 0.4),
        }),
      ).join(""),
  });
  scene.part({ "data-k": "consumer", "data-heat": "", style: "--heat:0.3" }, (part) =>
    server(part, { ...consumer, legs: { x0: [L.go, L.back], x1: [L.go, L.back] } }),
  );
  scene.part({ "data-k": "store", "data-state": DEDUPE.start ? undefined : "failed" }, (part) =>
    chip(part, {
      ...store,
      z: TOP,
      h: 4,
      cut: 2.5,
      legs: { x0: [L.go, L.back], x1: [L.go] },
      mark: true,
      print: (z) =>
        Array.from({ length: DEDUPE.messages }, (_, i) =>
          el("path", {
            class: "sram",
            "data-id": i + 1,
            "data-on": i < end.seen ? "" : undefined,
            d: rect(
              cam,
              store.x + 6 + (i % 2) * 9.4,
              store.y + 5 + Math.floor(i / 2) * 5.4,
              8,
              4,
              z,
              0.4,
            ),
          }),
        ).join(""),
    }),
  );
  chip(scene, {
    ...ledger,
    z: TOP,
    h: 4,
    cut: 3,
    legs: { x0: [L.go], y0: 4, y1: 4 },
    mark: true,
    lid: { inset: 4, h: 1.2 },
    print: (z) =>
      Array.from({ length: LEDGER_CELLS }, (_, i) =>
        el("path", {
          class: "cell pay",
          "data-pay": i,
          "data-on": i < end.applied ? "" : undefined,
          d: rect(
            cam,
            ledger.x + 8 + (i % 4) * 8.4,
            ledger.y + 8 + Math.floor(i / 4) * 8.4,
            6.6,
            6.6,
            z,
            0.6,
          ),
        }),
      ).join(""),
  });
  can(scene, 150, 18, 4.5, TOP, 10);
  scatter(scene, [
    [56, 20, "x"],
    [100, 88, "x"],
    [190, 92, "x"],
  ]);
  return figureSvg("dedupe", scene, W, H, label);
}
