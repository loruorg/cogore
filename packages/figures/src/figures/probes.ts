import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  PROBES_LAYOUT as L,
  meterCell,
  PROBES,
  probeLanes,
  probeRoute,
  probes,
  RESOURCES,
  type Resource,
} from "../models/probes";
import { chip, queueStrip, rect, trace } from "../parts";
import { chamfer } from "../solid";
import { el } from "../svg";
import { bench, entry, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Observability on a board: a panel with four meters along the back, and the network card,
 * the CPU, the disk and the memory along the front, each with a probe trace to its meter.
 * The still frame has only the CPU probe: its meter shows 40%, while the disk, full and with
 * a full queue, has no meter that shows it.
 */
export function probesFigure(label: string): BuiltFigure {
  const { board, panel, parts } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const model = probes(PROBES.start);
  const lanes = probeLanes();
  const wired = (r: Resource) => model.all || r === "cpu";
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [20, 82],
    print: (z) =>
      traces(
        cam,
        [lanes.in.slice(0, 2), lanes.in.slice(2), lanes.out.slice(0, 2), lanes.out.slice(2)],
        z,
      ) +
      RESOURCES.map((r) =>
        el("path", {
          class: wired(r) ? "tr-thin" : "tr-thin lane-off",
          "data-probe": r,
          d: trace(cam, probeRoute(r), z),
        }),
      ).join("") +
      el("g", { "data-k": "marks" }),
  });
  // The panel: one meter per resource, a bar of cells; dark when no probe feeds it.
  chip(scene, {
    ...panel,
    z: TOP,
    h: 4,
    cut: 3,
    legs: { y1: RESOURCES.map((r) => probeRoute(r)[1]?.[0] ?? 0) },
    mark: true,
    print: (z) =>
      RESOURCES.map((r) => {
        const lit = wired(r) ? Math.round(model.use[r] * PROBES.cells) : 0;
        return Array.from({ length: PROBES.cells }, (_, i) => {
          const c = meterCell(r, i);
          return el("path", {
            class: "mt",
            "data-mt": `${r}-${i}`,
            "data-on": i < lit ? "" : undefined,
            "data-hot": i < lit && model.use[r] >= 0.9 ? "" : undefined,
            d: rect(cam, c.x, c.y, c.w, c.d, z, 0.3),
          });
        }).join("");
      }).join(""),
  });
  entry(
    scene,
    parts.network.x,
    parts.network.y,
    [L.lane, L.back],
    parts.network.w,
    parts.network.d,
  );
  scene.part({ "data-k": "cpu", "data-heat": "", style: `--heat:${model.use.cpu}` }, (part) =>
    server(part, {
      ...parts.cpu,
      legs: { x0: [L.lane, L.back], x1: [L.lane, L.back], y0: [probeRoute("cpu")[0]?.[0] ?? 0] },
    }),
  );
  // The disk: a drive with its queue on the front face.
  const d = parts.disk;
  scene.part({ "data-k": "disk", "data-heat": "", style: "--heat:1" }, (part) =>
    chip(part, {
      ...d,
      z: TOP,
      h: 7,
      cut: 2.5,
      material: "metal",
      legs: { x0: [L.lane, L.back], y0: [probeRoute("disk")[0]?.[0] ?? 0] },
      side: queueStrip(cam, {
        x: d.x + 3,
        w: d.w - 6,
        face: d.y + d.d,
        z: TOP + 1.5,
        h: 4,
        count: 10,
        key: "disk",
      }).replace(/<path class="seg"/g, '<path class="seg" data-on=""'),
    }),
  );
  // The memory: a module standing in its socket, with its chips on the lit face.
  const m = parts.memory;
  const plate = m.x + m.w / 2 - 1.2;
  scene.solid(chamfer(m.x, m.y, m.w, m.d, 1), TOP, 3, { material: "plastic" });
  scene.solid(chamfer(plate, m.y + 1, 2.4, m.d - 2), TOP + 3, 14, { material: "board" });
  for (let k = 0; k < 4; k++)
    scene.solid(chamfer(plate + 2.4, m.y + 3 + k * 7.4, 0.9, 5.6), TOP + 7, 7, {
      material: "chip",
      sides: "body",
    });
  return figureSvg("probes", scene, W, H, label);
}
