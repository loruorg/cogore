import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { project } from "../iso";
import {
  barPath,
  RETRY_LAYOUT as L,
  RETRY,
  retryCalls,
  retryLoad,
  retryRoute,
  serviceLeg,
} from "../models/retries";
import { can, chip } from "../parts";
import { chamfer, onSide } from "../solid";
import { el, pathOf } from "../svg";
import { bench, scatter, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * A retry storm as a board: eight clients, one service, and a recorder panel that draws the
 * load in each quarter second. The service crashes at 1 s; with no jitter the retries come
 * back together in waves.
 */
export function retriesFigure(label: string): BuiltFigure {
  const { board, client, service, panel } = L;
  const extremes = [
    ...corners(0, 0, board.w, board.d, 0, TOP + 6),
    ...corners(panel.x, panel.y0, panel.x + 2.4, panel.y1, TOP, TOP + panel.z + panel.h),
  ];
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const load = retryLoad(retryCalls(RETRY.start, false));
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [120, 108],
    print: (z) =>
      traces(
        cam,
        Array.from({ length: RETRY.clients }, (_, i) => retryRoute(i)),
        z,
        "tr-thin",
      ) + el("g", { "data-k": "marks" }),
  });
  for (let i = 0; i < RETRY.clients; i++) {
    const y = client.y(i);
    chip(scene, {
      x: client.x,
      y,
      w: client.w,
      d: client.d,
      z: TOP,
      h: 2.4,
      cut: 1.5,
      legs: { x1: [y + client.d / 2] },
      mark: true,
    });
  }
  const legs = Array.from({ length: RETRY.clients }, (_, i) => serviceLeg(i));
  scene.part({ "data-k": "service", "data-heat": "", style: "--heat:0.2" }, (part) =>
    server(part, { ...service, legs: { x0: legs, x1: [56, 80] }, crack: true }),
  );
  // The recorder: a panel on two feet, a line at the normal load, one bar per quarter second.
  for (const y of [panel.y0 + 8, panel.y1 - 8])
    scene.solid(chamfer(panel.x - 4, y - 3, 10, 6, 1), TOP, panel.z, { material: "plastic" });
  const face = { axis: "x" as const, at: panel.x + 2.4 };
  const normal = TOP + panel.z + 2 + panel.unit;
  scene.solid(chamfer(panel.x, panel.y0, 2.4, panel.y1 - panel.y0, 0.6), TOP + panel.z, panel.h, {
    material: "board",
    onSides:
      load
        .map((value, k) =>
          el("path", {
            class: "bar",
            "data-bar": k,
            "data-hot": value >= 3 ? "" : undefined,
            d: barPath(cam, k, value),
          }),
        )
        .join("") +
      el("path", {
        class: "silk",
        d: pathOf(
          [
            [panel.y0 + 1, normal],
            [panel.y1 - 1, normal],
          ].map(([y, z]) => project(cam, [face.at, y as number, z as number])),
        ),
      }) +
      el("path", {
        class: "silk",
        d: onSide(cam, face, [
          [panel.y0 + 1, TOP + panel.z + 1.6],
          [panel.y1 - 1, TOP + panel.z + 1.6],
          [panel.y1 - 1, TOP + panel.z + panel.h - 1],
          [panel.y0 + 1, TOP + panel.z + panel.h - 1],
        ]),
      }),
  });
  can(scene, 160, 22, 4.5, TOP, 10);
  scatter(scene, [
    [96, 120, "x"],
    [170, 104, "x"],
  ]);
  return figureSvg("retries", scene, W, H, label);
}
