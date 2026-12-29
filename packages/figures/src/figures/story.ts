import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import { project, type Vec2 } from "../iso";
import { dbLoad, heatOf, p99, queueSegments } from "../models/story";
import { board, can, chip, crystal, disc, queueStrip, rect, smd, trace, vias } from "../parts";
import { chamfer, circle, onFloor } from "../solid";
import { el, pathOf } from "../svg";
import { STORY_LAYOUT as L } from "./story-layout";

const W = 640;

/**
 * The landing story as a bench object: a circuit board on standoffs on a fixture plate,
 * with a parts tray in front. The static frame is the end state: the cache sits on its
 * footprint, Postgres is cool.
 */
export function storyFigure(label: string): BuiltFigure {
  const top = L.boardTop;
  const { cache } = L;
  const extremes = [
    ...corners(-12, -12, 348, 258, -14, 0),
    ...corners(0, 0, 336, 170, 0, top),
    ...corners(8, 53.5, 40, 82.5, top, top + 18),
    ...corners(226, 28, 306, 112, top, top + 17),
  ];
  const H = fitHeight(extremes, W, { pad: 6 });
  const scene = stage(extremes, W, H, { pad: 6 });
  const cam = scene.cam;

  // Fixture plate on rubber feet.
  for (const [fx, fy] of [
    [8, 8],
    [328, 8],
    [328, 238],
    [8, 238],
  ] as const)
    scene.solid(circle(fx, fy, 7, 14), -14, 6, { material: "chip" });
  scene.solid(chamfer(-12, -12, 360, 270, 10), -8, 8, {
    material: "plate",
    onTop:
      el("path", { class: "silk", d: onFloor(cam, chamfer(-5, -5, 346, 256, 6), 0, true) }) +
      // Locating pins for the tray.
      [
        [26, 178],
        [322, 178],
      ]
        .map(([x, y]) =>
          el("path", { class: "hole", d: disc(cam, x as number, y as number, 2, 0) }),
        )
        .join(""),
  });

  // The board: traces, pads, silkscreen and vias on the top face.
  const lanes = (y: number) =>
    trace(
      cam,
      [
        [L.jackX, y],
        [L.dbX, y],
      ],
      top,
    );
  const cachePads = padPlans();
  board(scene, {
    x: 0,
    y: 0,
    w: 336,
    d: 170,
    z: top,
    thick: 4,
    cut: 8,
    holes: 9,
    stand: 10,
    print: (z) =>
      el("path", {
        class: "tr-pour",
        d: onFloor(
          cam,
          [
            [14, 124],
            [64, 124],
            [76, 136],
            [76, 160],
            [14, 160],
          ],
          z,
          true,
        ),
      }) +
      // Silkscreen outlines of the parts and the cache footprint.
      el("path", {
        class: "silk",
        d: [
          onFloor(cam, chamfer(4, 49.5, 42, 37, 2), z, true),
          onFloor(cam, chamfer(58, 30, 76, 76, 6), z, true),
          onFloor(cam, chamfer(144.5, 46.75, 59, 42.5, 4), z, true),
          onFloor(cam, chamfer(222, 24, 88, 92, 6), z, true),
        ].join(""),
      }) +
      // The label block: a frame and rule lines that stand for printed text.
      el("path", {
        class: "silk",
        d:
          onFloor(cam, chamfer(18, 128, 52, 28, 2), z, true) +
          onFloor(
            cam,
            [
              [22, 134],
              [52, 134],
            ],
            z,
          ) +
          onFloor(
            cam,
            [
              [22, 140],
              [62, 140],
            ],
            z,
          ) +
          onFloor(
            cam,
            [
              [22, 146],
              [44, 146],
            ],
            z,
          ),
      }) +
      el("path", { class: "silk-fill", d: onFloor(cam, chamfer(56, 144, 10, 8), z, true) }) +
      // The two lanes, then thin signal and power traces.
      el("path", { class: "tr", d: lanes(L.reqY) + lanes(L.respY), "data-k": "lanes" }) +
      el("path", {
        class: "tr-thin",
        d: [
          trace(
            cam,
            [
              [43.2, 58.25],
              [49.5, 58.25],
              [56, 51.75],
              [62.8, 51.75],
            ],
            z,
          ),
          trace(
            cam,
            [
              [43.2, 77.75],
              [49.5, 77.75],
              [56, 84.25],
              [62.8, 84.25],
            ],
            z,
          ),
          trace(
            cam,
            [
              [79.75, 101.2],
              [79.75, 110],
            ],
            z,
          ),
          trace(
            cam,
            [
              [86.25, 101.2],
              [86.25, 110],
            ],
            z,
          ),
          trace(
            cam,
            [
              [112.25, 101.2],
              [112.25, 116],
              [121, 124.75],
              [196, 124.75],
            ],
            z,
          ),
          trace(
            cam,
            [
              [129.2, 45.25],
              [136, 45.25],
              [142, 39.25],
              [226, 39.25],
            ],
            z,
          ),
          trace(
            cam,
            [
              [129.2, 90.75],
              [136, 90.75],
              [142, 96.75],
              [226, 96.75],
            ],
            z,
          ),
        ].join(""),
      }) +
      el("path", {
        class: "tr",
        d:
          trace(
            cam,
            [
              [236, 134],
              [236, 112],
            ],
            z,
          ) +
          trace(
            cam,
            [
              [290, 134],
              [290, 112],
            ],
            z,
          ),
        style: "stroke-width:3.4",
      }) +
      // Footprint pads for the cache legs. The cache solders them when it lands.
      cachePads
        .map((plan, i) =>
          el("path", { class: "pd", "data-pad": i, d: onFloor(cam, plan, z, true) }),
        )
        .join("") +
      el("path", {
        class: "pd",
        d: disc(cam, cache.x - 2.4, cache.y - 2.4, 1.1, z, 8),
      }) +
      vias(
        cam,
        [
          [196, 124.75],
          [136, 30],
          [140, 30],
          [144, 30],
          [212, 20],
          [216, 20],
          [100, 116],
          [104, 116],
          [314, 60],
          [314, 66],
          [314, 72],
        ],
        z,
      ) +
      // The energize head runs the request lane when the cache lands.
      el("path", {
        class: "energize",
        "data-k": "energize",
        pathLength: 1,
        "stroke-dasharray": "0 1",
        d: trace(
          cam,
          [
            [125.2, L.reqY],
            [L.dbX, L.reqY],
          ],
          z + 0.2,
        ),
      }),
  });

  // Users arrive through the network jack.
  scene.part({ "data-k": "jack" }, (part) => {
    chip(part, {
      x: 8,
      y: 53.5,
      w: 32,
      d: 29,
      z: top,
      h: 18,
      cut: 1.5,
      material: "metal",
      legs: { x1: 4 },
      print: (z) =>
        el("path", {
          class: "silk",
          d:
            onFloor(
              cam,
              [
                [14, 53.5],
                [14, 82.5],
              ],
              z,
            ) +
            onFloor(
              cam,
              [
                [34, 53.5],
                [34, 82.5],
              ],
              z,
            ),
        }) +
        el("path", { class: "fx-lamp", d: rect(cam, 9.5, 57, 3, 5, z) }) +
        el("path", { class: "fx-lamp", d: rect(cam, 9.5, 74, 3, 5, z) }),
    });
  });

  // The API server package with its decoupling parts.
  scene.part({ "data-k": "api" }, (part) => {
    chip(part, {
      x: 66,
      y: 38,
      w: 60,
      d: 60,
      z: top,
      h: 3.5,
      cut: 4,
      legs: { x0: 8, x1: 8, y0: 8, y1: 8 },
      lid: { inset: 9, h: 2 },
      mark: true,
    });
  });
  smd(scene, 60, 22, top, "x");
  smd(scene, 122, 22, top, "x");
  smd(scene, 134, 104, top, "y");
  smd(scene, 52, 100, top, "y");
  crystal(scene, 78, 110, top);
  can(scene, 150, 146, 6, top, 12);

  // Postgres: a large package with a lid and a queue strip on its front face.
  scene.part(
    { "data-k": "db", "data-heat": "", style: `--heat:${heatOf(dbLoad(true))}` },
    (part) => {
      part.solid(chamfer(226, 28, 80, 84, 5), top, 3, { material: "plastic" });
      chip(part, {
        x: 232,
        y: 34,
        w: 68,
        d: 72,
        z: top + 3,
        h: 12,
        cut: 4,
        mark: true,
        lid: { inset: 8, h: 2 },
        side: queueStrip(cam, {
          x: 236,
          w: 60,
          face: 106,
          z: top + 5.5,
          h: 6.5,
          count: 8,
          key: "db",
        }),
        print: (z) =>
          el("path", {
            class: "crack",
            "data-k": "crack",
            pathLength: 1,
            "stroke-dasharray": "0 1",
            d: pathOf(
              (
                [
                  [246, 48],
                  [256, 58],
                  [256, 68],
                  [268, 80],
                  [268, 88],
                  [278, 98],
                ] as Vec2[]
              ).map(([x, y]) => project(cam, [x, y, z])),
            ),
          }),
      });
    },
  );
  smd(scene, 212, 46, top, "y");
  smd(scene, 212, 84, top, "y");
  smd(scene, 310, 96, top, "y");
  can(scene, 236, 140, 7, top, 15);
  can(scene, 290, 140, 7, top, 15);
  can(scene, 320, 30, 5, top, 11);

  // The parts tray on the fixture, with spare parts in its pockets.
  const pocket = (x: number) => chamfer(x, 190, 58, 50, 3);
  scene.solid(chamfer(36, 182, 276, 66, 4), 0, 6, {
    material: "plastic",
    onTop: [44, 112, 180, 248]
      .map((x) => el("path", { class: "pocket", d: onFloor(cam, pocket(x), 6, true) }))
      .join(""),
  });
  scene.part({ "data-k": "spare-queue" }, (part) =>
    chip(part, {
      x: 50,
      y: 201,
      w: 46,
      d: 30,
      z: 6,
      h: 4,
      legs: { x0: 3, x1: 3 },
      mark: true,
      print: (z) =>
        Array.from({ length: 6 }, (_, i) =>
          el("path", { class: "seg", d: rect(cam, 56 + i * 6, 208, 4.4, 16, z) }),
        ).join(""),
    }),
  );
  scene.part({ "data-k": "spare-lb" }, (part) =>
    chip(part, {
      x: 189,
      y: 201,
      w: 40,
      d: 30,
      z: 6,
      h: 4,
      legs: { x0: 3, x1: 3 },
      mark: true,
      print: (z) =>
        el("path", {
          class: "tr-thin",
          d:
            trace(
              cam,
              [
                [195, 216],
                [205, 216],
              ],
              z,
            ) +
            trace(
              cam,
              [
                [205, 216],
                [213, 208],
                [223, 208],
              ],
              z,
            ) +
            trace(
              cam,
              [
                [205, 216],
                [223, 216],
              ],
              z,
            ) +
            trace(
              cam,
              [
                [205, 216],
                [213, 224],
                [223, 224],
              ],
              z,
            ),
        }),
    }),
  );
  scene.part({ "data-k": "spare-copy" }, (part) =>
    chip(part, {
      x: 256,
      y: 199,
      w: 42,
      d: 34,
      z: 6,
      h: 4,
      mark: true,
      lid: { inset: 6, h: 1.4 },
    }),
  );

  // The cache: on its footprint in the end state. The live code lifts it to the tray.
  scene.part({ "data-k": "cache" }, (part) =>
    chip(part, {
      x: cache.x,
      y: cache.y,
      w: cache.w,
      d: cache.d,
      z: top,
      h: cache.h,
      legs: { x0: 4, x1: 4 },
      mark: true,
      print: (z) =>
        Array.from({ length: 4 }, (_, row) =>
          Array.from({ length: 7 }, (_, col) =>
            el("path", {
              class: "cell",
              "data-on": (row * 7 + col) % 7 !== 6 ? "" : undefined,
              d: rect(cam, cache.x + 7 + col * 4.4, cache.y + 6 + row * 5.4, 3.2, 4, z),
            }),
          ).join(""),
        ).join(""),
    }),
  );

  // The traffic layer lies on the board top: after the board, before every part on it.
  scene.push(
    { x0: 0, x1: 336, y0: 0, y1: 170, z0: top, z1: top },
    el("g", { "data-k": "marks" }, staticMarks()),
  );
  // Parts in flight paint above everything.
  scene.push(
    { x0: -16, x1: 352, y0: -16, y1: 286, z0: 0, z1: 60 },
    el("g", { "data-k": "air" }),
    1,
  );
  // `story-board` is the hook the landing tests use.
  return figureSvg("story", scene, W, H, label, scene.render(), "story-board");

  function padPlans() {
    const plans: Vec2[][] = [];
    const legY = [58.25, 64.75, 71.25, 77.75];
    for (const y of legY) plans.push(chamfer(148.3, y - 1.3, 4.2, 2.6));
    for (const y of [...legY].reverse()) plans.push(chamfer(195.5, y - 1.3, 4.2, 2.6));
    return plans;
  }

  /** A few marks frozen on the lanes, so the static frame shows the traffic direction. */
  function staticMarks() {
    const a = project(cam, [1, 0, 0]);
    const o = project(cam, [0, 0, 0]);
    const deg = Math.round((Math.atan2(a[1] - o[1], a[0] - o[0]) * 1800) / Math.PI) / 10;
    const at = (x: number, y: number, back = false) => {
      const [sx, sy] = project(cam, [x, y, top + 0.3]);
      return el("path", {
        class: back ? "mk mk-back" : "mk",
        d: back ? "M-2.2 0h4.4" : "M-3 0h6",
        transform: `translate(${Math.round(sx * 10) / 10} ${Math.round(sy * 10) / 10}) rotate(${deg})`,
      });
    };
    return [
      at(52, L.reqY),
      at(60, L.reqY),
      at(134, L.reqY),
      at(140, L.reqY),
      at(214, L.reqY),
      at(138, L.respY, true),
      at(58, L.respY, true),
    ].join("");
  }
}

/** The numbers of the static frame (the end state), for the server readout. */
export function storyEnd() {
  const ms = p99(true);
  return { p99: ms, load: dbLoad(true), segments: queueSegments(ms) };
}
