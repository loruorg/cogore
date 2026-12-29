import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import {
  DONE,
  DRAIN_DEFAULT,
  DRAIN_SETS,
  type DrainSet,
  drainLanes,
  drainRulerCell,
  DRAIN_LAYOUT as L,
  QUEUE,
  queueCell,
  SIDE,
  workerBoxes,
} from "../models/drain";
import { setAttrs, setRef } from "../models/sets";
import { can, chip, rect } from "../parts";
import type { Scene } from "../scene";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";
import { bench, scatter, server, TOP, traces } from "./common";

const W = 520;

type Box = { x: number; y: number; w: number; d: number };

/** Tone attributes of a cell. */
const tone = (value: string) => ({
  "data-on": value === "on" ? "" : undefined,
  "data-hot": value === "hot" ? "" : undefined,
  "data-bad": value === "bad" ? "" : undefined,
  "data-lease": value === "lease" ? "" : undefined,
});

/** An empty footprint: an outline and bare pads where a part can land. */
function footprint(scene: Scene, box: Box, legs: readonly number[], z: number) {
  const cam = scene.cam;
  return (
    el("path", {
      class: "silk",
      d: onFloor(cam, chamfer(box.x - 5, box.y - 2.5, box.w + 10, box.d + 5, 2), z, true),
    }) +
    legs
      .map((y) => el("path", { class: "pd-bare", d: rect(cam, box.x - 3.6, y - 1.2, 4, 2.4, z) }))
      .join("")
  );
}

/**
 * A queue with a backlog: a producer, a queue with job cells (the head on the right),
 * workers with a job pad, a done store with done cells, and a side queue for a job that
 * always fails. The ruler along the front edge records the run. Gold cells are jobs; hot
 * cells, jobs that are late, wait too long, fail or run a second time. The still frame is
 * the set's start mode at the moment the set names (a deadline, the end of the tries).
 */
export function drainFigure(label: string, input?: unknown): BuiltFigure {
  const ref = setRef(input, DRAIN_SETS, DRAIN_DEFAULT);
  const set = DRAIN_SETS[ref.id] as DrainSet;
  const mode = set.modes[ref.mode] ?? set.modes[1];
  const frame = set.frame(ref.mode, set.still);
  const { board, queue, done, side, ruler } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 9);
  const view = { pad: 8 };
  const H = fitHeight(extremes, W, view);
  const scene = stage(extremes, W, H, view);
  const cam = scene.cam;
  const lanes = drainLanes(set);
  const boxes = workerBoxes(set);
  const hasSide = set.modes.some((m) => m.side);
  const rows = set.rows(ref.mode);
  const pads = set.pads(ref.mode);
  const pitch = ruler.w / set.ruler.cells;

  const print = (z: number) => {
    let text = traces(cam, [lanes.in, lanes.back], z);
    text += traces(
      cam,
      lanes.work.flatMap((w) => [w.to, w.back, w.done]),
      z,
    );
    if (hasSide) {
      text += traces(cam, [lanes.side], z);
      text += footprint(scene, side, [side.y + side.d / 2], z);
    }
    if (set.slots === 2) {
      const box = boxes[1] as Box;
      const cy = box.y + box.d / 2;
      text += footprint(scene, box, [cy - 3, cy + 3], z);
    }
    // The ruler: an outline, the cells of each row, check pads, and a tick.
    const top = set.ruler.pads ? ruler.pads - 3.5 : ruler.y - 3.5;
    const bottom = ruler.y + (set.ruler.rows - 1) * ruler.pitch + ruler.d + 3.5;
    text += el("path", {
      class: "silk",
      d: onFloor(cam, chamfer(ruler.x - 4, top, ruler.w + 8, bottom - top, 2), z, true),
    });
    rows.forEach((row, r) => {
      row.forEach((value, i) => {
        const box = drainRulerCell(set, r, i);
        text += el("path", {
          class: "dr-c",
          "data-rc": `${r}-${i}`,
          ...tone(value),
          d: rect(cam, box.x, box.y, box.w, box.d, z, 0.4),
        });
      });
    });
    if (set.ruler.pads)
      pads.forEach((value, i) => {
        const box = drainRulerCell(set, 0, i);
        const size = Math.min(2.6, pitch - 1.2);
        text += el("path", {
          class: "dr-k",
          "data-ck": i,
          "data-on": value === "on" ? "" : undefined,
          "data-fail": value === "fail" ? "" : undefined,
          d: rect(cam, box.x + box.w / 2 - size / 2, ruler.pads - size / 2, size, size, z, 0.3),
        });
      });
    if (set.tick !== undefined) {
      const x = ruler.x + set.tick * pitch;
      text += el("path", {
        class: "dr-l",
        d: onFloor(
          cam,
          [
            [x, top - 2],
            [x, bottom + 2],
          ],
          z,
        ),
      });
    }
    return text + el("g", { "data-k": "marks" });
  };

  bench(scene, { w: board.w, d: board.d, label: [8, 66], print });

  server(scene, {
    ...L.producer,
    legs: { x1: [L.req, L.resp] },
  });

  const queueLegs = set.slots === 1 ? [L.req, L.resp] : [44, 50, 56, 62];
  chip(scene, {
    ...queue,
    z: TOP,
    h: 4,
    cut: 3,
    legs: { x0: [L.req, L.resp], x1: queueLegs, ...(hasSide ? { y1: [L.sideLeg] } : {}) },
    mark: true,
    print: (z) => {
      let text = "";
      for (let k = 0; k < QUEUE; k++) {
        const box = queueCell(k);
        text += el("path", {
          class: "dr-j",
          "data-q": k,
          ...tone(frame.queue[k] ?? ""),
          d: rect(cam, box.x, box.y, box.w, box.d, z, 0.4),
        });
      }
      return text;
    },
  });

  boxes.forEach((box, k) => {
    const cy = box.y + box.d / 2;
    const job = (z: number) =>
      el("path", {
        class: "dr-w",
        "data-w": k,
        ...tone(frame.workers[k] ?? ""),
        d: rect(cam, box.x + 5, box.y + 6, box.w - 10, box.d - 12, z, 0.8),
      });
    const shown = k === 0 || mode.workers > k;
    scene.part({ "data-k": `worker-${k}`, style: shown ? undefined : "display:none" }, (part) => {
      if (set.worker === "outside")
        chip(part, {
          ...box,
          z: TOP,
          h: 4,
          cut: 2.5,
          material: "plastic",
          legs: { x0: [cy - 3, cy + 3], x1: [cy] },
          mark: true,
          print: job,
        });
      else
        chip(part, {
          ...box,
          z: TOP,
          h: 3,
          cut: 2.5,
          legs: { x0: [cy - 3, cy + 3], x1: [cy] },
          mark: true,
          print: job,
        });
    });
  });

  chip(scene, {
    ...done,
    z: TOP,
    h: 5,
    cut: 3,
    legs: { x0: set.slots === 1 ? [L.req + 3] : [L.req, L.resp] },
    mark: true,
    print: (z) => {
      let text = "";
      const cols = 4;
      const gap = 1;
      const cw = (done.w - 12 - gap * (cols - 1)) / cols;
      const rowsCount = DONE / cols;
      const cd = (done.d - 10 - gap * (rowsCount - 1)) / rowsCount;
      for (let i = 0; i < DONE; i++)
        text += el("path", {
          class: "dr-d",
          "data-d": i,
          ...tone(frame.done[i] ?? ""),
          d: rect(
            cam,
            done.x + 7 + (i % cols) * (cw + gap),
            done.y + 5 + Math.floor(i / cols) * (cd + gap),
            cw,
            cd,
            z,
            0.3,
          ),
        });
      return text;
    },
  });

  if (hasSide)
    scene.part({ "data-k": "side", style: mode.side ? undefined : "display:none" }, (part) =>
      chip(part, {
        ...side,
        z: TOP,
        h: 3.5,
        cut: 2,
        legs: { x0: [side.y + side.d / 2] },
        mark: true,
        print: (z) => {
          let text = "";
          const gap = 1;
          const cw = (side.w - 12 - gap * (SIDE - 1)) / SIDE;
          for (let i = 0; i < SIDE; i++)
            text += el("path", {
              class: "dr-j",
              "data-s": i,
              ...tone(frame.side[i] ?? ""),
              d: rect(cam, side.x + 9 + i * (cw + gap), side.y + 3.5, cw, side.d - 7, z, 0.3),
            });
          return text;
        },
      }),
    );

  can(scene, 215, 20, 4.5, TOP, 10);
  scatter(scene, [
    [60, 20, "x"],
    [120, 90, "x"],
    [210, 80, "y"],
    [184, 14, "x"],
  ]);
  return figureSvg("drain", scene, W, H, label, scene.render(), "", setAttrs(ref));
}
