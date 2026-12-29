import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import type { Vec2 } from "../iso";
import { can, chip, disc, rect } from "../parts";
import { chamfer, circle, onFloor, onSide } from "../solid";
import { el } from "../svg";
import { bench, entry, scatter, traces } from "./common";
import { MACHINE_LAYOUT, TOP } from "./layouts";

const W = 560;

/**
 * Chapter 1, one machine: a server board. Requests come in at the network cage and queue in
 * front of the CPU; eight core lamps on the heat sink show the busy cores; the sink heats with
 * the load. Memory and a drive sit on the same board, one trace away.
 */
export function machineFigure(label: string): BuiltFigure {
  const extremes = [
    ...corners(0, 0, 206, 150, 0, TOP),
    ...corners(150, 22, 196, 116, TOP, 40),
    ...corners(78, 45, 126, 93, TOP, 36),
  ];
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const lanes = MACHINE_LAYOUT;

  bench(scene, {
    w: 206,
    d: 150,
    label: [10, 122],
    print: (z) =>
      el("path", {
        class: "silk",
        d:
          onFloor(cam, chamfer(66, 33, 72, 72, 4), z, true) +
          onFloor(cam, chamfer(146, 20, 46, 98, 3), z, true),
      }) +
      traces(cam, [lanes.req, lanes.resp], z) +
      traces(
        cam,
        [
          ...[48, 56, 64, 72, 80, 88].map((y): Vec2[] => [
            [134, y],
            [150, y],
          ]),
          [
            [84, 101],
            [84, 110],
            [76, 118],
          ],
          [
            [90, 101],
            [90, 112],
            [79, 123],
          ],
          [
            [33.2, 62],
            [40, 62],
            [46, 56],
            [62, 56],
          ],
        ],
        z,
        "tr-thin",
      ) +
      [
        [62, 56],
        [140, 30],
        [144, 30],
        [140, 108],
        [144, 108],
      ]
        .map(([x, y]) =>
          el("path", { class: "via", d: disc(cam, x as number, y as number, 1.3, z, 10) }),
        )
        .join("") +
      el("g", { "data-k": "marks" }),
  });

  entry(scene, 4, 61, [65.5, 72.5]);

  // Voltage regulators behind the socket, and their capacitors.
  for (let i = 0; i < 5; i++)
    scene.solid(chamfer(72 + i * 12, 16, 8, 8, 1), TOP, 6, { material: "metal" });
  can(scene, 140, 20, 4, TOP, 9);
  can(scene, 58, 22, 4, TOP, 9);

  // CPU: socket, package, heat sink with core lamps on its front face, fins.
  scene.part({ "data-k": "cpu", "data-heat": "", style: "--heat:0.7" }, (part) => {
    part.solid(chamfer(70, 37, 64, 64, 3), TOP, 2.5, { material: "plastic" });
    part.solid(chamfer(76, 43, 52, 52, 2), TOP + 2.5, 1.5, { material: "chip" });
    const base = TOP + 4;
    const lamps = Array.from({ length: MACHINE_LAYOUT.cores }, (_, i) => {
      const u = 82 + i * 5.3;
      return el("path", {
        class: "seg",
        "data-q": "core",
        "data-on": i < 6 ? "" : undefined,
        d: onSide(cam, { axis: "y", at: 93 }, [
          [u, base + 1.4],
          [u + 3.6, base + 1.4],
          [u + 3.6, base + 4.6],
          [u, base + 4.6],
        ]),
      });
    }).join("");
    part.solid(chamfer(78, 45, 48, 48, 1.5), base, 6, { material: "sink", onSides: lamps });
    for (let i = 0; i < 9; i++)
      part.solid(chamfer(79.5 + i * 5.6, 46, 1.6, 46), base + 6, 16, { material: "sink" });
  });

  // Four memory sticks in their slots.
  for (let i = 0; i < 4; i++) {
    const x = 150 + i * 11;
    scene.solid(chamfer(x, 24, 6, 90, 1), TOP, 4, { material: "plastic" });
    scene.solid(chamfer(x + 1, 20, 4, 4, 0.5), TOP, 8, { material: "plastic" });
    scene.solid(chamfer(x + 1, 114, 4, 4, 0.5), TOP, 8, { material: "plastic" });
    const chips = Array.from({ length: 6 }, (_, j) => {
      const u = 31 + j * 13.5;
      return el("path", {
        class: "cell",
        d: onSide(cam, { axis: "x", at: x + 4 }, [
          [u, TOP + 9],
          [u + 10, TOP + 9],
          [u + 10, TOP + 22],
          [u, TOP + 22],
        ]),
      });
    }).join("");
    scene.solid(chamfer(x + 2, 26, 2, 86), TOP + 4, 26, { material: "board", onSides: chips });
  }

  // An M.2 drive on its connector and standoff.
  scene.solid(chamfer(70, 117, 7, 20, 1), TOP, 4, { material: "plastic" });
  scene.solid(chamfer(77, 119, 66, 16, 1), TOP + 2, 1, { material: "board" });
  chip(scene, { x: 84, y: 121, w: 22, d: 12, z: TOP + 3, h: 1.4, cut: 1 });
  chip(scene, { x: 112, y: 121.5, w: 13, d: 11, z: TOP + 3, h: 1.4, cut: 1, mark: true });
  scene.solid(circle(147, 127, 2.6, 12), TOP, 3, {
    material: "metal",
    onTop: el("path", { class: "hole", d: disc(cam, 147, 127, 1, TOP + 3, 8) }),
  });

  scatter(scene, [
    [56, 44, "y"],
    [56, 88, "y"],
    [138, 44, "y"],
    [36, 96, "x"],
    [176, 128, "x"],
    [176, 8, "x"],
  ]);
  scene.solid(chamfer(10, 100, 12, 10, 1), TOP, 2, {
    material: "chip",
    onTop: el("path", { class: "silk", d: rect(cam, 12, 102, 8, 6, TOP + 2) }),
  });

  return figureSvg("one-machine", scene, W, H, label);
}
