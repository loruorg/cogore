import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { VALVE_LAYOUT as L, VALVE, valve, valveRoutes } from "../models/valve";
import { can, chip, queueStrip } from "../parts";
import { chamfer } from "../solid";
import { el } from "../svg";
import { bench, scatter, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Backpressure as a board: a producer, a valve on its trace, a buffer of stacked memory
 * modules (one per power of ten) and two workers. The buffer is full; the valve closes for
 * the jobs the workers cannot take, and they turn back.
 */
export function valveFigure(label: string): BuiltFigure {
  const { board, producer, gate, buffer, worker } = L;
  const extremes = [
    ...corners(0, 0, board.w, board.d, 0, TOP + 6),
    ...corners(
      buffer.x,
      buffer.y,
      buffer.x + buffer.w,
      buffer.y + buffer.d,
      TOP,
      TOP + 4 * (buffer.h + buffer.gap),
    ),
  ];
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const start = valve(VALVE.start);
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [12, 88],
    print: (z) =>
      traces(
        cam,
        [
          [
            [producer.x + producer.w + 3.2, L.lane],
            [gate.x - 3.2, L.lane],
          ],
          [
            [gate.x + gate.w + 3.2, L.lane],
            [buffer.x - 3.2, L.lane],
          ],
          ...valveRoutes(),
        ],
        z,
      ) + el("g", { "data-k": "marks" }),
  });
  scene.part({ "data-k": "producer", "data-heat": "", style: "--heat:0.6" }, (part) =>
    server(part, { ...producer, legs: { x0: [50, 66], x1: [L.lane] } }),
  );
  // The valve: a body with a slot across the lane and a gate block that slides into it.
  chip(scene, {
    ...gate,
    z: TOP,
    h: 3,
    cut: 2,
    legs: { x0: [L.lane], x1: [L.lane] },
    mark: true,
  });
  scene.part({ "data-k": "gate" }, (part) =>
    part.solid(chamfer(gate.x + 7, L.lane - 4, 8, 8, 1), TOP + 3, 3.4, { material: "metal" }),
  );
  // The buffer: modules stacked on spacers; the front cells are the jobs that wait.
  for (let k = 0; k < 4; k++) {
    const z = TOP + k * (buffer.h + buffer.gap);
    const side = queueStrip(cam, {
      x: buffer.x + 3,
      w: buffer.w - 6,
      face: buffer.y + buffer.d,
      z: z + 0.6,
      h: buffer.h - 1.2,
      count: VALVE.cells,
      key: `m${k}`,
    }).replace(/<path class="seg"/g, '<path class="seg" data-on=""');
    scene.part(
      { "data-k": `module-${k}`, style: k < start.modules ? undefined : "display:none" },
      (part) => {
        if (k > 0)
          for (const [sx, sy] of [
            [buffer.x + 4, buffer.y + 4],
            [buffer.x + buffer.w - 7, buffer.y + 4],
            [buffer.x + 4, buffer.y + buffer.d - 7],
            [buffer.x + buffer.w - 7, buffer.y + buffer.d - 7],
          ] as const)
            part.solid(chamfer(sx, sy, 3, 3, 0.6), z - buffer.gap, buffer.gap, {
              material: "metal",
              sides: "body",
            });
        chip(part, {
          ...buffer,
          z,
          cut: 2.5,
          ...(k === 0 ? { legs: { x0: [L.lane], x1: [...L.outs] } } : {}),
          mark: k === 0,
          side,
        });
      },
    );
  }
  worker.rows.forEach((y, i) => {
    scene.part({ "data-k": `worker-${i}`, "data-heat": "", style: "--heat:0.9" }, (part) =>
      server(part, {
        x: worker.x,
        y: y - worker.d / 2,
        w: worker.w,
        d: worker.d,
        legs: { x0: [y], x1: [y - 5, y + 5] },
      }),
    );
  });
  can(scene, 92, 20, 4.5, TOP, 10);
  scatter(scene, [
    [60, 96, "x"],
    [160, 100, "x"],
    [170, 12, "x"],
  ]);
  return figureSvg("valve", scene, W, H, label);
}
