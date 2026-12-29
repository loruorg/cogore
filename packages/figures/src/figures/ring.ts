import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  arcOf,
  keyAt,
  RING_LAYOUT as L,
  moved,
  NODE_AT,
  nodeCenter,
  RING,
  ringPath,
  ringPoint,
} from "../models/ring";
import { disc } from "../parts";
import { onFloor } from "../solid";
import { el } from "../svg";
import { bench, server } from "./common";
import { TOP } from "./layouts";

const W = 460;

/**
 * Partitioning as a hash ring: an octagonal copper ring with 36 key pads and up to six node
 * packages around it. A key belongs to the first node after it on the ring. Lit pads are the
 * keys that moved when the last node joined; the lit arc is the share the new node took.
 */
export function ringFigure(label: string): BuiltFigure {
  const size = L.board;
  const extremes = corners(0, 0, size, size, 0, TOP + 6);
  const view = { pad: 8, elevation: 42 };
  const H = fitHeight(extremes, W, view);
  const scene = stage(extremes, W, H, view);
  const cam = scene.cam;
  const nodes = RING.start;
  const lit = new Set(moved(nodes, "ring"));
  const [arc0, arc1] = arcOf(nodes);
  bench(scene, {
    w: size,
    d: size,
    label: [L.cx - 17, L.cy - 9],
    print: (top) =>
      el("path", { class: "tr", d: onFloor(cam, ringPath(0, 1), top, true) }) +
      el("path", {
        class: "tr arc",
        "data-k": "arc",
        "data-on": "",
        d: onFloor(cam, ringPath(arc0, arc1), top),
      }) +
      NODE_AT.map((at, n) => {
        const { p, n: out } = ringPoint(at);
        const [cx, cy] = nodeCenter(n);
        return el("path", {
          class: "tr",
          "data-stub": n,
          style: n < nodes ? undefined : "display:none",
          d: onFloor(
            cam,
            [p, [cx - out[0] * (L.node / 2 + 3), cy - out[1] * (L.node / 2 + 3)]],
            top,
          ),
        });
      }).join("") +
      Array.from({ length: RING.keys }, (_, i) => {
        const { p } = ringPoint(keyAt(i));
        return el("path", {
          class: "pd key",
          "data-key": i,
          "data-on": lit.has(i) ? "" : undefined,
          d: disc(cam, p[0], p[1], 2.5, top, 10),
        });
      }).join("") +
      el("g", { "data-k": "marks" }),
  });
  NODE_AT.forEach((_, n) => {
    const [cx, cy] = nodeCenter(n);
    const half = L.node / 2;
    scene.part({ "data-k": `node-${n}`, style: n < nodes ? undefined : "display:none" }, (part) =>
      server(part, {
        x: cx - half,
        y: cy - half,
        w: L.node,
        d: L.node,
        legs: { x0: [cy - 5, cy, cy + 5], x1: [cy - 5, cy, cy + 5] },
      }),
    );
  });
  return figureSvg("ring", scene, W, H, label);
}
