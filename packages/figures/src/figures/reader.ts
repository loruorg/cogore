import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import type { Camera } from "../iso";
import { READER_LAYOUT as L, PAGE_LINES, pageRoutes, READER, toolRoute } from "../models/reader";
import { can, chip, disc, rect } from "../parts";
import type { Scene } from "../scene";
import { chamfer, circle, onFloor } from "../solid";
import { el } from "../svg";
import { bench, footprint, scatter, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Trust boundaries on a board: a web page plate with text lines, some of them hidden orders
 * (hot). A filter stops most known attacks. A reader chip with no tool traces sits between
 * the page and the agent, which is wired to three tools: email, database and payments.
 */
export function readerFigure(label: string): BuiltFigure {
  const { board, page, filter, reader: r, agent, tools, tool } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const routes = pageRoutes();
  const toolRoutes = Array.from({ length: READER.tools }, (_, t) => toolRoute(t));
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [62, 84],
    print: (z) =>
      traces(cam, [routes.toFilter, routes.toAgent, ...toolRoutes], z) +
      footprint(cam, { ...r, legs: 1 }, z) +
      el("g", { "data-k": "marks" }),
  });
  // The page: lines of text; the hot ones are hidden orders for the agent.
  const top = TOP + page.h;
  let lines = "";
  let orders = "";
  PAGE_LINES.forEach(([length, hidden], k) => {
    const y = page.y + 6 + k * 6;
    const d = onFloor(
      cam,
      [
        [page.x + 5, y],
        [page.x + 5 + length, y],
      ],
      top,
    );
    if (hidden) orders += d;
    else lines += d;
  });
  scene.solid(chamfer(page.x, page.y, page.w, page.d, 2), TOP, page.h, {
    material: "plastic",
    onTop: el("path", { class: "silk", d: lines }) + el("path", { class: "inj", d: orders }),
  });
  chip(scene, {
    ...filter,
    z: TOP,
    h: 3,
    cut: 2,
    legs: { x0: [L.lane], x1: [L.lane] },
    print: (z) =>
      el("path", {
        class: "hole",
        d: Array.from({ length: 9 }, (_, i) =>
          disc(cam, filter.x + 5 + (i % 3) * 5, filter.y + 5 + Math.floor(i / 3) * 5, 1.2, z, 8),
        ).join(""),
      }),
  });
  // The reader: it reads the page and has no traces to any tool.
  scene.part({ "data-k": "reader", style: READER.start ? undefined : "display:none" }, (part) =>
    chip(part, {
      ...r,
      z: TOP,
      h: 3,
      cut: 2.5,
      legs: { x0: [L.lane], x1: [L.lane] },
      mark: true,
      lid: { inset: 4, h: 1.4 },
      print: (z) => lamp(cam, r.x + r.w - 10, r.y + r.d - 9, z),
    }),
  );
  scene.part({ "data-k": "agent" }, (part) =>
    chip(part, {
      ...agent,
      z: TOP,
      h: 3,
      cut: 2.5,
      legs: { x0: [L.lane], x1: [L.lane], y0: [L.tap], y1: [L.tap] },
      mark: true,
      lid: { inset: 6, h: 1.6 },
      print: (z) => lamp(cam, agent.x + agent.w - 12.5, agent.y + agent.d - 11, z),
    }),
  );
  tools.forEach((at, t) => {
    scene.part({ "data-k": `tool-${t}` }, (part) => toolChip(part, at.x, at.y, tool.w, tool.d, t));
  });
  can(scene, 92, 22, 4.5, TOP, 10);
  scatter(scene, [
    [120, 98, "x"],
    [176, 102, "x"],
    [54, 16, "y"],
  ]);
  return figureSvg("reader", scene, W, H, label);
}

const lamp = (cam: Camera, x: number, y: number, z: number) =>
  el("path", { class: "fx-lamp", "data-lamp": "", d: rect(cam, x, y, 4, 2.6, z) });

/** A tool chip with its lamp and a glyph: email (a letter), database (discs), payments (a coin). */
function toolChip(scene: Scene, x: number, y: number, w: number, d: number, t: number) {
  const cam = scene.cam;
  chip(scene, {
    x,
    y,
    w,
    d,
    z: TOP,
    h: 3,
    cut: 2,
    legs: { x0: [y + d / 2] },
    print: (z) => {
      const gx = x + 4;
      const gy = y + 3;
      const glyph =
        t === 0
          ? el("path", {
              class: "silk",
              d:
                onFloor(cam, chamfer(gx, gy, 10, 8), z, true) +
                onFloor(
                  cam,
                  [
                    [gx, gy],
                    [gx + 5, gy + 4],
                    [gx + 10, gy],
                  ],
                  z,
                ),
            })
          : t === 1
            ? ""
            : el("path", { class: "pd", d: disc(cam, gx + 5, gy + 4, 3.6, z) });
      return glyph + lamp(cam, x + w - 6, y + d - 5, z);
    },
  });
  // The database glyph: a small drum on the chip.
  if (t === 1)
    scene.solid(circle(x + 9, y + 7, 3.4, 16), TOP + 3, 3.5, {
      material: "metal",
      onTop: el("path", { class: "silk", d: disc(cam, x + 9, y + 7, 2, TOP + 6.5) }),
    });
}
