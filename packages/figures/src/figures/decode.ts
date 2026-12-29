import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  DECODE,
  decode,
  decodeLane,
  heatText,
  DECODE_LAYOUT as L,
  laneEnd,
  SUBSTRATE_TOP,
  slotCell,
  stripCell,
  weightRoute,
} from "../models/decode";
import { can, chip, rect, smd } from "../parts";
import { chamfer } from "../solid";
import { el } from "../svg";
import { bench, scatter, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Inference on a board: a GPU package with a die and four memory stacks, a tray of 64
 * request slots and a token strip. Each step the die reads the weights from every stack,
 * then gives one token to each request in the batch. The still frame shows batch 32 and one
 * finished answer on the strip.
 */
export function decodeFigure(label: string): BuiltFigure {
  const { board, substrate: sub, die, stack, tray, strip } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const start = decode(DECODE.start);
  const lanes = Array.from({ length: DECODE.lanes }, (_, k) => decodeLane(k));
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [180, 22],
    print: (z) =>
      traces(cam, lanes, z, "tr-thin") +
      traces(
        cam,
        [
          [
            [L.link, tray.y + tray.d + 3.2],
            [L.link, strip.y - 3.2],
          ],
        ],
        z,
        "tr-thin",
      ) +
      el("g", { "data-k": "marks" }),
  });
  // The package substrate: the wide memory buses and the lanes out of the die are printed
  // on it, with a mark layer of its own so the stacks hide the marks behind them.
  const top = TOP + SUBSTRATE_TOP;
  chip(scene, {
    ...sub,
    z: TOP,
    cut: 3,
    material: "plastic",
    print: (z) =>
      traces(
        cam,
        Array.from({ length: L.stacks.length }, (_, s) => weightRoute(s)).flatMap((route) =>
          [-4.5, 0, 4.5].map((dx) => route.map(([x, y]) => [x + dx, y] as [number, number])),
        ),
        z,
        "tr-thin",
      ) +
      traces(
        cam,
        L.bus.map((y) => [
          [die.x + die.w, y],
          [sub.x + sub.w - 0.5, y],
        ]),
        z,
        "tr-thin",
      ) +
      el("g", { "data-k": "gpu-marks" }),
  });
  scene.part(
    { "data-k": "die", "data-heat": "", style: `--heat:${heatText(start.compute)}` },
    (part) =>
      chip(part, {
        ...die,
        z: top,
        cut: 2,
        material: "die",
        print: (z) =>
          Array.from({ length: 15 }, (_, i) =>
            el("path", {
              class: "blk",
              d: rect(
                cam,
                die.x + 4 + (i % 5) * 6.6,
                die.y + 4 + Math.floor(i / 5) * 6.8,
                5.2,
                5.4,
                z,
                0.5,
              ),
            }),
          ).join(""),
      }),
  );
  // Decoupling parts on the substrate, beside the die.
  for (const [x, y, along] of [
    [18, 42, "y"],
    [18, 60, "y"],
    [76, 24, "x"],
    [76, 82, "x"],
  ] as const)
    smd(scene, x, y, top, along);
  // Memory stacks: thin plates on top of each other, a metal plate on top.
  L.stacks.forEach((at, s) => {
    scene.part({ "data-k": `stack-${s}` }, (part) => {
      for (let p = 0; p < stack.plates; p++)
        part.solid(chamfer(at.x, at.y, stack.w, stack.d, 1), top + p * stack.plate, stack.plate, {
          material: p === stack.plates - 1 ? "metal" : "chip",
        });
    });
  });
  chip(scene, {
    ...tray,
    z: TOP,
    h: 4,
    cut: 3,
    legs: {
      x0: Array.from({ length: DECODE.lanes }, (_, k) => laneEnd(k)),
      y1: [L.link],
    },
    mark: true,
    print: (z) =>
      Array.from({ length: DECODE.grid * DECODE.grid }, (_, i) => {
        const c = slotCell(i);
        return el("path", {
          class: "slot",
          "data-slot": i,
          "data-on": i < start.batch ? "" : undefined,
          d: rect(cam, c.x, c.y, c.size, c.size, z, 0.6),
        });
      }).join(""),
  });
  chip(scene, {
    ...strip,
    z: TOP,
    h: 3,
    cut: 2,
    legs: { y0: [L.link] },
    print: (z) =>
      Array.from({ length: DECODE.strip }, (_, k) => {
        const c = stripCell(k);
        return el("path", {
          class: "tok",
          "data-tk": k,
          "data-on": "",
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.5),
        });
      }).join(""),
  });
  can(scene, 198, 64, 4.5, TOP, 10);
  scatter(scene, [
    [100, 8, "x"],
    [20, 98, "x"],
    [180, 50, "y"],
  ]);
  return figureSvg("decode", scene, W, H, label);
}
