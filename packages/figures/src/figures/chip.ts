import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import type { Vec2 } from "../iso";
import { CHIP, CHIP_START, chipTracks } from "../models/chip";
import { can, chip, disc, rect } from "../parts";
import { chamfer, line3, onFloor } from "../solid";
import { el } from "../svg";
import { bench, scatter, traces } from "./common";
import { TOP } from "./layouts";

const W = 560;
const VIEW = { pad: 8, elevation: 40 };

/** Level flags of the static frame: every level above the hit was checked and missed. */
const state = (level: number) =>
  level < CHIP_START ? { "data-miss": "" } : level === CHIP_START ? { "data-on": "" } : {};

/**
 * The memory ladder as a server board: a CPU package with its die open to view (four cores,
 * each with an L1 and an L2, one shared L3, a memory controller and an IO block), two memory
 * sticks and an NVMe drive. A read walks outward from a core until a level holds its data.
 */
export function chipFigure(label: string): BuiltFigure {
  const { board, pkg, die, dimm, nvme } = CHIP;
  const extremes = [
    ...corners(0, 0, board.w, board.d, 0, TOP),
    ...corners(pkg.x, pkg.y, pkg.x + pkg.w, pkg.y + pkg.d, TOP, TOP + 6),
  ];
  const H = fitHeight(extremes, W, VIEW);
  const scene = stage(extremes, W, H, VIEW);
  const cam = scene.cam;
  const tracks = chipTracks(TOP);
  const mcV = die.y + (CHIP.mc.v0 + CHIP.mc.v1) / 2;
  const ioV = die.y + (CHIP.io.v0 + CHIP.io.v1) / 2;
  const pkgEdge = pkg.x + pkg.w;
  const slot = CHIP.dimms[0];
  const nvmeY = (nvme.y0 + nvme.y1) / 2;

  // Board traces: the memory bus to the sticks and four PCIe lanes to the drive.
  const bus: Vec2[][] = [-6, -3, 0, 3, 6].map((dy) => [
    [pkgEdge, mcV + dy],
    [slot, mcV + dy],
  ]);
  const lanes: Vec2[][] = [-4.5, -1.5, 1.5, 4.5].map((dy) => [
    [pkgEdge, ioV + dy],
    [nvme.x0, ioV + dy],
  ]);
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [168, 84],
    print: (z) =>
      traces(cam, [...bus, ...lanes], z, "tr-thin") +
      el("path", {
        class: "silk",
        d:
          onFloor(cam, chamfer(pkg.x - 5, pkg.y - 5, pkg.w + 10, pkg.d + 10, 4), z, true) +
          onFloor(cam, chamfer(nvme.x0 - 10, nvme.y0 - 4, nvme.x1 - nvme.x0 + 14, 28, 3), z, true),
      }) +
      [
        [97, 18],
        [101, 18],
        [120, 24],
        [124, 24],
      ]
        .map(([x, y]) =>
          el("path", { class: "via", d: disc(cam, x as number, y as number, 1.3, z, 10) }),
        )
        .join("") +
      el("g", { "data-k": "marks" }),
  });

  // The socket frame and the package substrate with its land pads.
  scene.solid(chamfer(pkg.x - 3, pkg.y - 3, pkg.w + 6, pkg.d + 6, 3), TOP, 1.2, {
    material: "plastic",
  });
  const lands = (z: number) => {
    let d = "";
    for (let i = 0; i < 12; i++) {
      const t = pkg.x + 8 + i * 5.6;
      d += rect(cam, t, pkg.y + 3, 2.4, 2.4, z);
      d += rect(cam, pkg.x + 3, pkg.y + 8 + i * 5.6, 2.4, 2.4, z);
    }
    return el("path", { class: "pd", d });
  };
  const base = TOP + 1.2;
  scene.solid(chamfer(pkg.x, pkg.y, pkg.w, pkg.d, 2.5), base, pkg.h - 1.2, {
    material: "chip",
    onTop:
      lands(TOP + pkg.h) +
      el("path", {
        class: "pd",
        d: disc(cam, pkg.x + pkg.w - 5, pkg.y + pkg.d - 5, 1.6, TOP + pkg.h, 10),
      }),
  });

  // The die, with its blocks printed on the top face.
  const top = TOP + pkg.h + die.h;
  const at = (u: number, v: number, w: number, d: number, cut = 0.6) =>
    rect(cam, die.x + u, die.y + v, w, d, top, cut);
  let blocks = "";
  let srams = "";
  CHIP.rows.forEach(([v0, v1], row) => {
    const walk = row === CHIP.walkRow;
    blocks += el("path", {
      class: walk ? "blk blk-on" : "blk",
      d: at(CHIP.core.u0, v0, CHIP.core.u1 - CHIP.core.u0, v1 - v0),
    });
    srams += el("path", {
      class: "sram",
      ...(walk ? { "data-lv": 0, ...state(0) } : {}),
      d: at(CHIP.l1.u0, v0 + 2, CHIP.l1.u1 - CHIP.l1.u0, v1 - v0 - 4, 0.4),
    });
    srams += el("path", {
      class: "sram",
      ...(walk ? { "data-lv": 1, ...state(1) } : {}),
      d: [0, 1, 2]
        .map((k) => {
          const h = (v1 - v0 - 2) / 3;
          return at(CHIP.l2.u0, v0 + 1 + k * h, CHIP.l2.u1 - CHIP.l2.u0, h - 0.8, 0.4);
        })
        .join(""),
    });
  });
  const { l3, mc, io } = CHIP;
  const cw = (l3.u1 - l3.u0 - 1) / l3.cols;
  const ch = (l3.v1 - l3.v0 - 1) / l3.rows;
  let cells = "";
  for (let c = 0; c < l3.cols; c++)
    for (let r = 0; r < l3.rows; r++)
      cells += at(l3.u0 + 0.5 + c * cw, l3.v0 + 0.5 + r * ch, cw - 1, ch - 1, 0.4);
  srams += el("path", { class: "sram", "data-lv": 2, ...state(2), d: cells });
  blocks += el("path", { class: "blk", d: at(mc.u0, mc.v0, mc.u1 - mc.u0, mc.v1 - mc.v0) });
  blocks += el("path", { class: "blk", d: at(io.u0, io.v0, io.u1 - io.u0, io.v1 - io.v0) });
  // The read path over the die: a thin bus from the core to the controllers.
  const bus3 = el("path", {
    class: "tr-thin",
    d:
      line3(cam, [...tracks.head, ...tracks.dram.slice(1, 3)]) +
      line3(cam, [tracks.head[3] ?? [0, 0, 0], ...tracks.nvme.slice(1, 3)]),
  });
  scene.solid(chamfer(die.x, die.y, die.w, die.d, 1), TOP + pkg.h, die.h, {
    material: "die",
    onTop: blocks + srams + bus3,
  });

  // Two memory modules lying flat in their connectors, chips up.
  for (const x of CHIP.dimms) {
    scene.solid(chamfer(x, dimm.y0 - 2, 3.4, dimm.y1 - dimm.y0 + 4, 0.6), TOP, 3.4, {
      material: "plastic",
    });
    const top = TOP + 3.4;
    const chips = Array.from({ length: 4 }, (_, j) =>
      rect(cam, x + 6, dimm.y0 + 2.5 + j * 12, dimm.w - 9, 9.5, top + 1, 0.5),
    ).join("");
    scene.solid(chamfer(x + 3.4, dimm.y0, dimm.w, dimm.y1 - dimm.y0, 1), TOP + 2.4, 1, {
      material: "board",
    });
    for (let j = 0; j < 4; j++)
      scene.solid(chamfer(x + 6, dimm.y0 + 2.5 + j * 12, dimm.w - 9, 9.5, 0.5), TOP + 3.4, 1, {
        material: "chip",
        sides: "body",
      });
    scene.push(
      { x0: x + 6, x1: x + dimm.w - 3, y0: dimm.y0, y1: dimm.y1, z0: top + 1, z1: top + 1 },
      el("path", { class: "sram", "data-lv": 3, ...state(3), d: chips }),
      1,
    );
  }

  // The NVMe drive: connector, stick, controller and two flash packages.
  scene.solid(chamfer(nvme.x0 - 2, nvme.y0 + 1, 6, nvme.y1 - nvme.y0 - 2, 1), TOP, 4, {
    material: "plastic",
  });
  scene.solid(
    chamfer(nvme.x0 + 2, nvme.y0 + 2, nvme.x1 - nvme.x0 - 4, nvme.y1 - nvme.y0 - 4, 1),
    TOP + 2,
    1,
    {
      material: "board",
    },
  );
  chip(scene, {
    x: nvme.x0 + 8,
    y: nvme.y0 + 4,
    w: 14,
    d: 12,
    z: TOP + 3,
    h: 1.4,
    cut: 1,
    mark: true,
  });
  for (const x of [nvme.x0 + 28, nvme.x0 + 50])
    chip(scene, {
      x,
      y: nvme.y0 + 3.5,
      w: 18,
      d: 13,
      z: TOP + 3,
      h: 1.6,
      cut: 1,
      print: (z) =>
        el("path", {
          class: "sram",
          "data-lv": 4,
          ...state(4),
          d: [0, 1, 2]
            .map((k) => rect(cam, x + 2.5 + k * 4.6, nvme.y0 + 6, 3.6, 8, z, 0.4))
            .join(""),
        }),
    });
  scene.solid(chamfer(nvme.x1 - 3, nvmeY - 2.4, 4.8, 4.8, 2), TOP, 3, { material: "metal" });

  // Power: regulators behind the socket and their capacitors; a few small parts.
  for (let i = 0; i < 4; i++)
    scene.solid(chamfer(18 + i * 12, 5, 8, 8, 1), TOP, 5, { material: "metal" });
  can(scene, 74, 9, 4, TOP, 9);
  can(scene, 154, 72, 4.5, TOP, 10);
  can(scene, 154, 102, 4.5, TOP, 10);
  scatter(scene, [
    [96, 26, "y"],
    [176, 70, "x"],
    [180, 16, "x"],
  ]);
  return figureSvg("chip", scene, W, H, label);
}
