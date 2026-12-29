import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { CANARY, CANARY_LAYOUT as L, lbLeg, serverRoute, serverY } from "../models/canary";
import { can, chip, rect, trace } from "../parts";
import { el } from "../svg";
import { bench, entry, footprint, scatter, server, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Deployment on a board: users, a balancer with three strike cells for each server lane, and
 * five servers. A gold pad on a lid marks the new build. The still frame is the end of a
 * canary: the canary failed three health checks and the balancer took it out (it lifted off
 * its footprint); the four stable servers carry all traffic.
 */
export function canaryFigure(label: string): BuiltFigure {
  const { board, lb, server: s } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const routes = Array.from({ length: CANARY.servers }, (_, k) => serverRoute(k));
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [12, 90],
    print: (z) =>
      traces(
        cam,
        [
          [
            [33.2, L.in],
            [lb.x - 3.2, L.in],
          ],
          [
            [lb.x - 3.2, L.out],
            [33.2, L.out],
          ],
        ],
        z,
      ) +
      routes
        .map((route, k) =>
          el("path", {
            class: k === CANARY.canary ? "tr lane-off" : "tr",
            "data-lane": k,
            d: trace(cam, route, z),
          }),
        )
        .join("") +
      footprint(cam, { x: s.x, y: serverY(CANARY.canary) - s.d / 2, w: s.w, d: s.d, legs: 1 }, z) +
      el("g", { "data-k": "marks" }),
  });
  entry(scene, 4, 50, [L.in, L.out]);
  chip(scene, {
    ...lb,
    z: TOP,
    h: 4,
    cut: 3,
    legs: {
      x0: [L.in, L.out],
      x1: Array.from({ length: CANARY.servers }, (_, k) => lbLeg(k)),
    },
    mark: true,
    print: (z) =>
      Array.from({ length: CANARY.servers }, (_, k) =>
        Array.from({ length: CANARY.strikes }, (_, i) =>
          el("path", {
            class: "sk",
            "data-sk": `${k}-${i}`,
            "data-on": k === CANARY.canary ? "" : undefined,
            d: rect(cam, lb.x + lb.w - 18 + i * 4.6, lbLeg(k) - 1.8, 3.6, 3.6, z, 0.4),
          }),
        ).join(""),
      ).join(""),
  });
  for (let k = 0; k < CANARY.servers; k++) {
    const y = serverY(k);
    const isCanary = k === CANARY.canary;
    scene.part({ "data-k": `srv-${k}`, style: isCanary ? "display:none" : undefined }, (part) =>
      server(part, {
        x: s.x,
        y: y - s.d / 2,
        w: s.w,
        d: s.d,
        legs: { x0: [y] },
        print: (z) =>
          el("path", {
            class: "ver",
            "data-ver": k,
            "data-on": isCanary ? "" : undefined,
            d: rect(cam, s.x + 10, y - 2.2, 6, 4.4, z, 0.6),
          }),
      }),
    );
  }
  can(scene, 112, 104, 4.5, TOP, 10);
  scatter(scene, [
    [100, 14, "x"],
    [206, 40, "y"],
    [206, 80, "y"],
  ]);
  return figureSvg("canary", scene, W, H, label);
}
