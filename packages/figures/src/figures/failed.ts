import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { project, type Vec2 } from "../iso";
import { failedSegments, FAILED as L, resolveFailed } from "../models/failed";
import { can, chip, queueStrip, rect, trace } from "../parts";
import type { Scene } from "../scene";
import { chamfer, circle, onFloor } from "../solid";
import { el, pathOf } from "../svg";
import { bench, entry, scatter, traces } from "./common";
import { TOP } from "./layouts";

const W = 420;

/** The box of the mark layer: over everything. */
const top3 = (board: { w: number; d: number }) => ({
  x0: 0,
  x1: board.w,
  y0: 0,
  y1: board.d,
  z0: TOP + 30,
  z1: TOP + 30,
});
const REQ = 35;
const RESP = 41;

/** Five octilinear segments across a top face, from the left to the right side. */
function crackPoints(x: number, y: number, w: number, d: number): Vec2[] {
  return [
    [x, y + d * 0.3],
    [x + w * 0.22, y + d * 0.3],
    [x + w * 0.22 + d * 0.25, y + d * 0.55],
    [x + w * 0.58, y + d * 0.55],
    [x + w * 0.58 + d * 0.2, y + d * 0.75],
    [x + w, y + d * 0.75],
  ];
}

/** Marks drawn in the static frame (dashes along x): queue wait as stacked pulses. */
function dashes(cam: Scene["cam"], centers: readonly Vec2[], z: number, tone: string): string {
  const d = centers
    .map(([x, y]) => pathOf([project(cam, [x - 1.6, y, z]), project(cam, [x + 1.6, y, z])]))
    .join("");
  return d ? el("path", { class: "mk", "data-tone": tone, d }) : "";
}

/** `count` centers from `x` back along -x, 4.4 apart. */
const row = (x: number, y: number, count: number): Vec2[] =>
  Array.from({ length: count }, (_, i) => [x - i * 4.4, y]);

/**
 * The part that broke first in a run, as it was: an overloaded server with its queue full, a
 * store that cracked or filled up, or a link as a pipe that is full or cut. `data` comes from
 * the first post-mortem step.
 */
export function failedFigure(label: string, input?: unknown): BuiltFigure {
  const data = resolveFailed(input);
  const { board } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 20);
  const H = fitHeight(extremes, W, { pad: 6 });
  const scene = stage(extremes, W, H, { pad: 6 });
  const cam = scene.cam;
  const lit = failedSegments(data);
  const heat = data.state === "overload" || data.state === "full" ? 1 : 0;
  const marks = el(
    "g",
    {
      "data-k": "marks",
      "data-shape": data.shape,
      "data-state": data.state,
      "data-load": data.load,
    },
    data.shape === "link"
      ? dashes(
          cam,
          data.state === "cut"
            ? [...row(73, L.pipe.y - 2, 3), ...row(73, L.pipe.y + 2, 2)]
            : [...row(106, L.pipe.y - 2, 15), ...row(104, L.pipe.y + 2, 15)],
          TOP + L.pipe.z + L.pipe.h + 0.3,
          data.state === "cut" ? "fail" : "slow",
        )
      : data.state === "overload"
        ? dashes(cam, row(58, REQ, 6), TOP + 0.3, "slow")
        : "",
  );

  if (data.shape === "link") {
    const { pipe } = L;
    bench(scene, {
      w: board.w,
      d: board.d,
      label: [56, 52],
      print: () => "",
    });
    // Two switches; the link between them is a duct with two lanes on top.
    for (const box of [L.left, L.right])
      chip(scene, {
        ...box,
        z: TOP,
        h: 14,
        cut: 1,
        material: "metal",
        legs: { y0: 3, y1: 3 },
        print: (z) =>
          el("path", {
            class: "fx-lamp",
            "data-lamp": "",
            d: rect(cam, box.x + 3, box.y + 3, 3, 2.4, z),
          }),
      });
    const top = TOP + pipe.z + pipe.h;
    const pieces: [number, number][] =
      data.state === "cut"
        ? [
            [pipe.x0, (pipe.x0 + pipe.x1) / 2 - 4],
            [(pipe.x0 + pipe.x1) / 2 + 4, pipe.x1],
          ]
        : [[pipe.x0, pipe.x1]];
    for (const [x0, x1] of pieces)
      scene.part({ "data-k": "pipe", "data-heat": "", style: `--heat:${heat}` }, (part) =>
        part.solid(chamfer(x0, pipe.y - pipe.d / 2, x1 - x0, pipe.d, 0.8), TOP + pipe.z, pipe.h, {
          material: "plastic",
          onTop: el("path", {
            class: "tr-thin",
            d:
              trace(
                cam,
                [
                  [x0 + 1, pipe.y - 2],
                  [x1 - 1, pipe.y - 2],
                ],
                top,
              ) +
              trace(
                cam,
                [
                  [x0 + 1, pipe.y + 2],
                  [x1 - 1, pipe.y + 2],
                ],
                top,
              ),
          }),
        }),
      );
    for (const x of [pipe.x0 + 12, pipe.x1 - 12])
      scene.solid(circle(x, pipe.y, 2, 8), TOP, pipe.z, { material: "metal", sides: "body" });
    scatter(scene, [
      [70, 10, "x"],
      [90, 64, "x"],
    ]);
    scene.push(top3(board), marks, 2);
    return figureSvg("failed", scene, W, H, label);
  }

  bench(scene, {
    w: board.w,
    d: board.d,
    label: [10, 54],
    print: (z) =>
      traces(
        cam,
        [
          [
            [33.2, REQ],
            [62.8, REQ],
          ],
          [
            [62.8, RESP],
            [33.2, RESP],
          ],
        ],
        z,
      ),
  });
  entry(scene, 4, 30, [REQ, RESP]);

  if (data.shape === "server") {
    const s = L.server;
    scene.part(
      {
        "data-k": "part",
        "data-heat": "",
        "data-state": data.state === "down" ? "failed" : undefined,
        style: `--heat:${heat}`,
      },
      (part) =>
        chip(part, {
          ...s,
          z: TOP,
          h: 3,
          cut: 2.5,
          legs: { x0: [REQ, RESP], x1: [26, 34, 42, 50] },
          mark: true,
          lid: { inset: 8, h: 1.6 },
          side: queueStrip(cam, {
            x: s.x + 4,
            w: s.w - 8,
            face: s.y + s.d,
            z: TOP + 0.5,
            h: 2,
            count: 8,
            key: "q",
          }).replace(/data-i="(\d)"/g, (whole, i) =>
            Number(i) < lit ? `${whole} data-on=""` : whole,
          ),
          print: (z) =>
            el("path", {
              class: "fx-lamp",
              "data-lamp": "",
              "data-state": data.state === "down" ? "off" : "hot",
              d: rect(cam, s.x + s.w - 15, s.y + s.d - 13, 4, 2.6, z),
            }) +
            (data.state === "down"
              ? el("path", {
                  class: "crack",
                  "data-k": "crack",
                  pathLength: 1,
                  d: onFloor(cam, crackPoints(s.x + 10, s.y + 10, s.w - 20, s.d - 20), z),
                })
              : ""),
        }),
    );
  } else {
    // A store: three platters stacked on spacers, like a disk pack.
    const { store: st } = L;
    scene.part(
      {
        "data-k": "part",
        "data-heat": "",
        "data-state": data.state === "down" ? "failed" : undefined,
        style: `--heat:${heat}`,
      },
      (part) => {
        for (let i = 0; i < 3; i++) {
          const z = TOP + i * (st.disc + st.gap);
          if (i > 0)
            part.solid(circle(st.cx, st.cy, st.r - 4, 8), z - st.gap, st.gap, {
              material: "metal",
              sides: "body",
            });
          const topZ = z + st.disc;
          part.solid(circle(st.cx, st.cy, st.r, 8), z, st.disc, {
            material: "chip",
            ...(i === 2
              ? {
                  onTop:
                    Array.from({ length: 8 }, (_, k) =>
                      el("path", {
                        class: "seg",
                        "data-q": "q",
                        "data-on": k < lit ? "" : undefined,
                        d: rect(cam, st.cx - 14 + k * 3.6, st.cy + 7, 2.6, 4, topZ, 0.4),
                      }),
                    ).join("") +
                    el("path", {
                      class: "fx-lamp",
                      "data-lamp": "",
                      "data-state": data.state === "down" ? "off" : "hot",
                      d: rect(cam, st.cx + 8, st.cy - 12, 4, 2.6, topZ),
                    }) +
                    (data.state === "down"
                      ? el("path", {
                          class: "crack",
                          "data-k": "crack",
                          pathLength: 1,
                          d: onFloor(cam, crackPoints(st.cx - 19, st.cy - 12, 38, 24), topZ),
                        })
                      : ""),
                }
              : {}),
          });
        }
      },
    );
    // Its legs on the board: pads under the bottom platter.
    scene.push(
      { x0: 66, x1: 70, y0: 30, y1: 46, z0: TOP, z1: TOP },
      el("path", {
        class: "pd",
        d: rect(cam, 63, REQ - 1.2, 6, 2.4, TOP) + rect(cam, 63, RESP - 1.2, 6, 2.4, TOP),
      }),
    );
  }
  can(scene, 128, 12, 4, TOP, 9);
  scatter(scene, [
    [50, 12, "x"],
    [128, 64, "x"],
  ]);
  scene.push(top3(board), marks, 2);
  return figureSvg("failed", scene, W, H, label);
}
