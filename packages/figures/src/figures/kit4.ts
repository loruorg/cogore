import type { Vec2 } from "../iso";
import { PACKAGE, type PartShape } from "../models/stages";
import { chip, queueStrip, rect } from "../parts";
import type { Scene } from "../scene";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";
import { server, TOP } from "./common";

/**
 * Round 4 part builders: one package per part family, centered on a plan point, so a figure
 * can place any part of a board where the board puts it.
 */

/** Legs on the left and right sides, at the center row. */
const sideLegs = (cy: number, d: number) => {
  const step = Math.max(2.6, d / 4);
  return { x0: [cy - step, cy, cy + step], x1: [cy - step, cy, cy + step] };
};

/** Cells on a package top, for the cache and the queue faces. */
export function cellGrid(
  cam: Scene["cam"],
  o: { x: number; y: number; w: number; d: number; cols: number; rows: number; z: number },
  cls: string,
  key = "",
): string {
  const gap = 1;
  const cw = (o.w - gap * (o.cols + 1)) / o.cols;
  const cd = (o.d - gap * (o.rows + 1)) / o.rows;
  let text = "";
  for (let r = 0; r < o.rows; r++)
    for (let c = 0; c < o.cols; c++)
      text += el("path", {
        class: cls,
        ...(key ? { [key]: r * o.cols + c } : {}),
        d: rect(cam, o.x + gap + c * (cw + gap), o.y + gap + r * (cd + gap), cw, cd, o.z, 0.4),
      });
  return text;
}

/**
 * A part package centered at (cx, cy): a network cage for clients, a lidded package for
 * stores, a package with a queue strip, a cache with cells, a plastic package for outside
 * services, a server for compute. `crack` draws a crack on a server lid.
 */
export function shapePart(
  scene: Scene,
  shape: PartShape,
  cx: number,
  cy: number,
  o: { crack?: boolean; lean?: boolean } = {},
) {
  const cam = scene.cam;
  const { w, d } = PACKAGE[shape];
  const x = cx - w / 2;
  const y = cy - d / 2;
  const legs = o.lean ? undefined : sideLegs(cy, d);
  if (o.lean) {
    // A thumbnail: one body per part, in the material of its family.
    const material = shape === "client" ? "metal" : shape === "outside" ? "plastic" : "chip";
    const h = shape === "client" ? 8 : shape === "store" ? 6 : 4;
    chip(scene, { x, y, w, d, z: TOP, h, cut: shape === "client" ? 1 : 2.5, material });
    return;
  }
  switch (shape) {
    case "client":
      chip(scene, {
        x,
        y,
        w,
        d,
        z: TOP,
        h: 8,
        cut: 1,
        material: "metal",
        ...(o.lean ? {} : { legs: { x1: [cy - 3, cy + 3] } }),
        print: (z) =>
          el("path", {
            class: "silk",
            d: onFloor(
              cam,
              [
                [x + 4, y],
                [x + 4, y + d],
              ],
              z,
            ),
          }) + el("path", { class: "fx-lamp", d: rect(cam, x + 1.2, cy - 2, 2, 4, z) }),
      });
      return;
    case "store":
      chip(scene, {
        x,
        y,
        w,
        d,
        z: TOP,
        h: 5,
        cut: 3,
        ...(legs ? { legs } : {}),
        mark: true,
        lid: { inset: 3, h: 1.4 },
        print: (z) =>
          el("path", {
            class: "silk",
            d: onFloor(cam, chamfer(x + 6, y + 5, w - 12, d - 10, 1), z, true),
          }),
      });
      return;
    case "queue":
      chip(scene, {
        x,
        y,
        w,
        d,
        z: TOP,
        h: 4,
        cut: 2.5,
        ...(legs ? { legs } : {}),
        mark: true,
        side: o.lean
          ? ""
          : queueStrip(cam, {
              x: x + 3,
              w: w - 6,
              face: y + d,
              z: TOP + 1,
              h: 2,
              count: 6,
              key: "q",
            }),
      });
      return;
    case "cache":
      chip(scene, {
        x,
        y,
        w,
        d,
        z: TOP,
        h: 3.5,
        cut: 2.5,
        ...(legs ? { legs } : {}),
        mark: true,
        print: (z) =>
          cellGrid(cam, { x: x + 4, y: y + 3, w: w - 7, d: d - 6, cols: 3, rows: 2, z }, "sram"),
      });
      return;
    case "outside":
      chip(scene, {
        x,
        y,
        w,
        d,
        z: TOP,
        h: 4,
        cut: 2.5,
        material: "plastic",
        ...(legs ? { legs } : {}),
        print: (z) =>
          el("path", {
            class: "silk",
            d: onFloor(cam, chamfer(x + 3, y + 3, w - 6, d - 6, 1.5), z, true),
          }),
      });
      return;
    default:
      server(scene, {
        x,
        y,
        w,
        d,
        ...(o.lean ? { legs: 0 } : { legs: sideLegs(cy, d) }),
        crack: Boolean(o.crack),
      });
  }
}

/** Where a trace meets a package: the edge of its plan box, on the side toward `to`. */
export function edgePoint(shape: PartShape, cx: number, cy: number, to: Vec2): Vec2 {
  const { w, d } = PACKAGE[shape];
  const dx = to[0] - cx;
  const dy = to[1] - cy;
  if (Math.abs(dx) * d >= Math.abs(dy) * w) return [cx + (Math.sign(dx) || 1) * (w / 2 + 3.2), cy];
  return [cx, cy + (Math.sign(dy) || 1) * (d / 2 + 3.2)];
}
