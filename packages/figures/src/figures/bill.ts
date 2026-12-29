import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { BILL, bill, billHeat, busRoute, coinAt, BILL_LAYOUT as L, socket } from "../models/bill";
import { can, chip, disc, rect } from "../parts";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";
import { bench, entry, scatter, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Cost on a board: requests enter a balancer that spreads them over small one-vCPU hosts on
 * a bus with ten sockets. Each host has a gold price pad; the bill meter lights one coin per
 * host. The still frame is 1,500 req/s on the Node API: three hosts, three coins.
 */
export function billFigure(label: string): BuiltFigure {
  const { board, balancer: lb, host, meter } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 8);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const start = bill(BILL.start, BILL.runtime);
  const sockets = Array.from({ length: BILL.sockets }, (_, i) => i);
  const stubs = sockets.map((i) => busRoute(i).slice(1));
  const mid = lb.x + lb.w / 2;
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [10, 72],
    print: (z) =>
      traces(
        cam,
        [
          [
            [33.2, L.ask],
            [lb.x - 3.2, L.ask],
          ],
          [
            [lb.x - 3.2, L.answer],
            [33.2, L.answer],
          ],
          [
            [lb.x + lb.w + 3.2, L.bus],
            [socket(BILL.sockets - 1).x + host.w / 2, L.bus],
          ],
        ],
        z,
      ) +
      traces(
        cam,
        [
          ...stubs,
          [
            [mid, lb.y + lb.d + 3.2],
            [mid, meter.y + meter.d / 2],
            [meter.x - 3.2, meter.y + meter.d / 2],
          ],
        ],
        z,
        "tr-thin",
      ) +
      // Sockets: a silk outline and a bare pad on the bus side.
      el("path", {
        class: "silk",
        d: sockets
          .map((i) => {
            const at = socket(i);
            const y = at.row === 0 ? at.y - 2.5 : at.y - 5;
            return onFloor(cam, chamfer(at.x - 2.5, y, host.w + 5, host.d + 7.5, 1.5), z, true);
          })
          .join(""),
      }) +
      sockets
        .map((i) => {
          const at = socket(i);
          const y = at.row === 0 ? at.y + host.d - 0.4 : at.y - 3.6;
          return el("path", {
            class: "pd-bare",
            d: rect(cam, at.x + host.w / 2 - 1.2, y, 2.4, 4, z),
          });
        })
        .join("") +
      el("g", { "data-k": "marks" }),
  });
  entry(scene, 4, 40, [L.ask, L.answer]);
  chip(scene, {
    ...lb,
    z: TOP,
    h: 3,
    cut: 2.5,
    legs: { x0: [L.ask, L.answer], x1: [L.bus], y1: [mid] },
    mark: true,
  });
  // Every socket has its host; the ones past the count wait off the board.
  for (const i of sockets) {
    const at = socket(i);
    const x = at.x + host.w / 2;
    scene.part(
      {
        "data-k": `host-${i}`,
        "data-heat": "",
        style: `--heat:${billHeat(start.use)}${i < start.hosts ? "" : ";display:none"}`,
      },
      (part) =>
        chip(part, {
          x: at.x,
          y: at.y,
          w: host.w,
          d: host.d,
          z: TOP,
          h: 3,
          cut: 2,
          legs: at.row === 0 ? { y1: [x] } : { y0: [x] },
          // The price pad: what this host costs each month.
          print: (z) =>
            el("path", {
              class: "pd",
              d: rect(cam, at.x + host.w - 7.5, at.y + host.d - 7.5, 5, 5, z, 0.8),
            }),
        }),
    );
  }
  chip(scene, {
    ...meter,
    z: TOP,
    h: 3,
    cut: 2,
    legs: { x0: [meter.y + meter.d / 2] },
    print: (z) =>
      sockets
        .map((k) => {
          const [cx, cy] = coinAt(k);
          return el("path", {
            class: "coin",
            "data-coin": k,
            "data-on": k < start.hosts ? "" : undefined,
            d: disc(cam, cx, cy, 3.8, z),
          });
        })
        .join(""),
  });
  can(scene, 212, 24, 4.5, TOP, 10);
  scatter(scene, [
    [208, 62, "y"],
    [40, 18, "x"],
  ]);
  return figureSvg("bill", scene, W, H, label);
}
