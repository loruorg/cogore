import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { LINK_LAYOUT as L, LINK, laneY, link } from "../models/link";
import { can, chip, queueStrip, rect, trace } from "../parts";
import { chamfer } from "../solid";
import { el } from "../svg";
import { bench, scatter, traces } from "./common";
import { TOP } from "./layouts";

const W = 520;

/**
 * Bandwidth as a cable: a host board with a CPU and a network card, and a duct to the switch
 * with one lane per 1,000 Mbps. The open lanes are the card's speed; the images that do not
 * fit wait in the card's queue.
 */
export function linkFigure(label: string): BuiltFigure {
  const { board, cpu, nic, duct, sw } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 14);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const start = link(LINK.start, 0);
  const mid = (duct.y0 + duct.y1) / 2;
  bench(scene, {
    w: 150,
    d: board.d,
    label: [12, 74],
    print: (z) =>
      traces(
        cam,
        [44, 49, 54].map((y) => [
          [cpu.x + cpu.w + 3.2, y],
          [nic.x - 3.2, y],
        ]),
        z,
        "tr-thin",
      ),
  });
  chip(scene, {
    ...cpu,
    z: TOP,
    h: 3,
    cut: 2.5,
    legs: { x1: [44, 49, 54] },
    mark: true,
    lid: { inset: 5, h: 1.4 },
  });
  scene.part({ "data-k": "nic", "data-heat": "", style: "--heat:0.8" }, (part) =>
    chip(part, {
      ...nic,
      z: TOP,
      h: 4,
      cut: 2,
      legs: { x0: [44, 49, 54] },
      mark: true,
      side: queueStrip(cam, {
        x: nic.x + 2,
        w: nic.w - 4,
        face: nic.y + nic.d,
        z: TOP + 0.6,
        h: 2.6,
        count: 8,
        key: "nic",
      }).replace(/<path class="seg"/g, '<path class="seg" data-on=""'),
    }),
  );
  // The duct on two posts, its lanes printed on top.
  const top = TOP + duct.z + duct.h;
  scene.part({ "data-k": "duct" }, (part) =>
    part.solid(
      chamfer(duct.x0, duct.y0, duct.x1 - duct.x0, duct.y1 - duct.y0, 1),
      TOP + duct.z,
      duct.h,
      {
        material: "plastic",
        onTop: Array.from({ length: L.lanes }, (_, k) =>
          el("path", {
            class: k < start.lanes ? "tr-thin lane" : "tr-thin lane lane-off",
            "data-lane": k,
            d: trace(
              cam,
              [
                [duct.x0 + 1, laneY(k)],
                [duct.x1 - 1, laneY(k)],
              ],
              top,
            ),
          }),
        ).join(""),
      },
    ),
  );
  for (const x of [duct.x0 + 14, duct.x1 - 14])
    scene.solid(chamfer(x - 2, mid - 2, 4, 4, 1), 0, TOP + duct.z, {
      material: "metal",
      sides: "body",
    });
  // The switch on the floor beside the host board.
  scene.solid(chamfer(sw.x - 6, sw.y - 6, sw.w + 12, sw.d + 12, 3), -4, 4, { material: "plate" });
  chip(scene, {
    ...sw,
    z: 0,
    h: TOP + 12,
    cut: 1,
    material: "metal",
    print: (z) =>
      el("path", { class: "fx-lamp", d: rect(cam, sw.x + 4, sw.y + 4, 3, 2.4, z) }) +
      el("path", { class: "fx-lamp", d: rect(cam, sw.x + 9, sw.y + 4, 3, 2.4, z) }),
  });
  can(scene, 120, 14, 4.5, TOP, 10);
  scatter(scene, [
    [96, 86, "x"],
    [130, 76, "x"],
  ]);
  scene.push(
    { x0: 0, x1: board.w, y0: 0, y1: board.d, z0: top + 8, z1: top + 8 },
    el("g", { "data-k": "marks" }),
    2,
  );
  return figureSvg("link", scene, W, H, label);
}
