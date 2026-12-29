import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  APPROVAL,
  approval,
  approvalRoutes,
  backlog,
  gateCell,
  APPROVAL_LAYOUT as L,
  queueCell,
  workerHalf,
} from "../models/approval";
import { can, chip, rect } from "../parts";
import { chamfer, circle, onFloor } from "../solid";
import { el } from "../svg";
import { bench, footprint, scatter, traces } from "./common";
import { TOP } from "./layouts";

const W = 540;

/**
 * Authorization on a board: a job queue feeds a worker service with 64 workers (8 cells of 8,
 * drawn as halves of 4). A refund waits for a person at the key lock. On one queue the
 * waiting refunds hold 60 workers (hot), and the safe updates wait in the job queue. The
 * approval queue's socket stays empty in the still frame.
 */
export function approvalFigure(label: string): BuiltFigure {
  const { board, queue, workers, lock, gate } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 13);
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  const cam = scene.cam;
  const start = approval(APPROVAL.start);
  const routes = approvalRoutes();
  bench(scene, {
    w: board.w,
    d: board.d,
    label: [150, 92],
    print: (z) =>
      traces(cam, [routes.toWorkers, routes.toLock, routes.toGate, routes.gateToLock], z) +
      footprint(cam, { ...gate, legs: 1 }, z) +
      el("g", { "data-k": "marks" }),
  });
  chip(scene, {
    ...queue,
    z: TOP,
    h: 4,
    cut: 3,
    legs: { x1: [L.work, L.side] },
    print: (z) =>
      Array.from({ length: queue.cells }, (_, k) => {
        const c = queueCell(k);
        return el("path", {
          class: "jq",
          "data-jq": k,
          "data-on": k < backlog(start.safeRuns) ? "" : undefined,
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.5),
        });
      }).join(""),
  });
  chip(scene, {
    ...workers,
    z: TOP,
    h: 4,
    cut: 3,
    legs: { x0: [L.work], x1: [L.work] },
    print: (z) =>
      // Each cell of 8 workers has a silk frame around its two halves of 4.
      el("path", {
        class: "silk",
        d: Array.from({ length: APPROVAL.cells }, (_, c) => {
          const a = workerHalf(2 * c);
          const b = workerHalf(2 * c + 1);
          return onFloor(
            cam,
            chamfer(a.x - 1, a.y - 1, a.w + 2, b.y + b.d - a.y + 2, 0.8),
            z,
            true,
          );
        }).join(""),
      }) +
      Array.from({ length: APPROVAL.halves }, (_, h) => {
        const c = workerHalf(h);
        return el("path", {
          class: "wk",
          "data-wk": h,
          "data-held": h < start.heldHalves ? "" : undefined,
          d: rect(cam, c.x, c.y, c.w, c.d, z, 0.5),
        });
      }).join(""),
  });
  // The key lock: a person turns the key to approve a refund.
  const cx = lock.x + lock.w / 2;
  const cy = lock.y + lock.d / 2;
  scene.part({ "data-k": "lock" }, (part) => {
    part.solid(chamfer(lock.x, lock.y, lock.w, lock.d, 2), TOP, 2, {
      material: "metal",
      onTop: el("path", {
        class: "fx-lamp",
        "data-lamp": "",
        "data-state": "idle",
        d: rect(cam, lock.x + 1.6, lock.y + 1.6, 3.2, 3.2, TOP + 2),
      }),
    });
    part.solid(circle(cx, cy, lock.r, 18), TOP + 2, 5, { material: "metal" });
    part.solid(chamfer(cx - 0.7, cy - 4, 1.4, 8, 0.5), TOP + 7, 5.5, { material: "pad" });
  });
  // The approval queue: it lands between the job queue and the lock when it is on.
  scene.part({ "data-k": "gate", style: APPROVAL.start ? undefined : "display:none" }, (part) =>
    chip(part, {
      ...gate,
      z: TOP,
      h: 4,
      cut: 2.5,
      legs: { x0: [L.side], x1: [L.side] },
      print: (z) =>
        Array.from({ length: APPROVAL.halves }, (_, k) => {
          const c = gateCell(k);
          return el("path", {
            class: "aq",
            "data-aq": k,
            "data-on": k < start.queuedCells ? "" : undefined,
            d: rect(cam, c.x, c.y, c.w, c.d, z, 0.5),
          });
        }).join(""),
    }),
  );
  can(scene, 64, 100, 4.5, TOP, 10);
  scatter(scene, [
    [150, 10, "x"],
    [196, 96, "x"],
    [54, 14, "x"],
  ]);
  return figureSvg("approval", scene, W, H, label);
}
