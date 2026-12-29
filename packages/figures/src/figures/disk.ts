import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { coldCell, DISK, diskLanes, flashCell, DISK_LAYOUT as L } from "../models/disk";
import { can, chip, rect, trace } from "../parts";
import { chamfer } from "../solid";
import { el } from "../svg";
import { bench, scatter, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Storage on a board: a service that writes logs, a local drive with 40 flash cells (10 GB
 * free) and an object store on a lower shelf of stacked plates. The still frame keeps the logs
 * on the host: the drive is three quarters full.
 */
export function diskFigure(label: string): BuiltFigure {
  const { board, service, drive, cold } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 12);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const lanes = diskLanes();
  const filled = Math.round(DISK.stillFill * DISK.cells);
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [14, 78],
    print: (z) =>
      traces(cam, [lanes.write], z) +
      el("path", { class: "tr lane-off", "data-ship": "", d: trace(cam, lanes.ship, z) }) +
      el("g", { "data-k": "marks" }),
  });
  scene.part({ "data-k": "service" }, (part) =>
    server(part, { ...service, legs: { x1: [L.write] } }),
  );
  // The drive: a metal shell with the flash cells on its label side.
  chip(scene, {
    ...drive,
    z: TOP,
    h: 5,
    cut: 3,
    material: "metal",
    legs: { x0: [L.write], x1: [L.ship] },
    print: (z) =>
      Array.from({ length: DISK.cells }, (_, i) => {
        const c = flashCell(i);
        return el("path", {
          class: "fl",
          "data-fl": i,
          "data-on": i < filled ? "" : undefined,
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.5),
        });
      }).join("") +
      el("path", {
        class: "fx-lamp",
        "data-lamp": "",
        d: rect(cam, drive.x + drive.w - 10, drive.y + drive.d - 6, 4, 2.4, z),
      }),
  });
  // The object store: three plates on spacers, the top one holds the shipped logs.
  for (let k = 0; k < 3; k++)
    scene.solid(chamfer(cold.x, cold.y, cold.w, cold.d, 2.5), TOP + k * 4, 2.6, {
      material: k === 2 ? "chip" : "plastic",
      onTop:
        k === 2
          ? Array.from({ length: DISK.coldCells }, (_, i) => {
              const c = coldCell(i);
              return el("path", {
                class: "fl",
                "data-cold": i,
                d: rect(cam, c.x, c.y, c.w, c.d, TOP + 10.6, 0.5),
              });
            }).join("")
          : "",
    });
  for (let k = 0; k < 2; k++)
    for (const [sx, sy] of [
      [cold.x + 3, cold.y + 3],
      [cold.x + cold.w - 6, cold.y + 3],
      [cold.x + 3, cold.y + cold.d - 6],
      [cold.x + cold.w - 6, cold.y + cold.d - 6],
    ] as const)
      scene.solid(chamfer(sx, sy, 3, 3, 0.5), TOP + 2.6 + k * 4, 1.4, {
        material: "metal",
        sides: "body",
      });
  can(scene, 140, 92, 4.5, TOP, 10);
  scatter(scene, [
    [150, 12, "x"],
    [30, 14, "x"],
    [96, 92, "x"],
  ]);
  return figureSvg("disk", scene, W, H, label);
}
