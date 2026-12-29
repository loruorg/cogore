import { type BuiltFigure, corners, type FigureKind, figureSvg, fitHeight, stage } from "../figure";
import type { Vec2 } from "../iso";
import {
  CACHE,
  caching,
  dbHeat,
  fleet,
  QUEUE,
  queueSteady,
  shardHeat,
  shardLoads,
} from "../models/chapters";
import { can, chip, crystal, disc, rect, trace } from "../parts";
import type { Scene } from "../scene";
import { chamfer, onFloor, onSide } from "../solid";
import { el } from "../svg";
import { bench, entry, footprint, scatter, server, traces } from "./common";
import {
  CACHING_LAYOUT,
  COPIES_LAYOUT,
  FAILURE_LAYOUT,
  FLEET_LAYOUT,
  QUEUE_LAYOUT,
  SHARDS_LAYOUT,
  TOP,
} from "./layouts";

const W = 560;

/** A board figure: fit the camera to the board and its tallest parts, then draw. */
function boardFigure(
  kind: FigureKind,
  label: string,
  size: { w: number; d: number; tall?: number },
  draw: (scene: Scene) => void,
): BuiltFigure {
  const extremes = corners(0, 0, size.w, size.d, 0, TOP + (size.tall ?? 6));
  const H = fitHeight(extremes, W, { pad: 8 });
  const scene = stage(extremes, W, H, { pad: 8 });
  draw(scene);
  return figureSvg(kind, scene, W, H, label);
}

const marks = () => el("g", { "data-k": "marks" });

/** Chapter 2, caching: hits turn back at the cache, misses run on to the database. */
export function cachingFigure(label: string): BuiltFigure {
  const L = CACHING_LAYOUT;
  return boardFigure("caching", label, { w: 232, d: 132 }, (scene) => {
    const cam = scene.cam;
    const { cache, db } = L;
    bench(scene, {
      w: 232,
      d: 132,
      label: [10, 104],
      print: (z) =>
        traces(cam, [L.req, L.resp], z) +
        traces(
          cam,
          [
            [
              [60, 90],
              [60, 100],
              [66, 106],
            ],
            [
              [190, 92],
              [190, 108],
            ],
            [
              [204, 92],
              [204, 108],
            ],
          ],
          z,
          "tr-thin",
        ) +
        el("path", {
          class: "silk",
          d:
            onFloor(cam, chamfer(cache.x - 6, cache.y - 4, cache.w + 12, cache.d + 8, 3), z, true) +
            onFloor(cam, chamfer(db.x - 6, db.y - 4, db.w + 12, db.d + 8, 3), z, true),
        }) +
        [
          [100, 20],
          [104, 20],
          [160, 112],
          [164, 112],
        ]
          .map(([x, y]) =>
            el("path", { class: "via", d: disc(cam, x as number, y as number, 1.3, z, 10) }),
          )
          .join("") +
        marks(),
    });
    entry(scene, 4, 55.5, [60, 67]);
    scene.part({ "data-k": "api" }, (part) =>
      server(part, {
        x: 46,
        y: 38,
        w: 46,
        d: 52,
        legs: { x0: [48, 54, 60, 67, 73, 80], x1: [48, 54, 60, 67, 73, 80] },
        lamp: false,
      }),
    );
    crystal(scene, 56, 106, TOP);
    // The cache: an SRAM array. Lit cells are the share of keys it keeps.
    const lit = CACHE.start;
    scene.part({ "data-k": "cache" }, (part) =>
      chip(part, {
        x: cache.x,
        y: cache.y,
        w: cache.w,
        d: cache.d,
        z: TOP,
        h: 4,
        legs: { x0: [36, 48, 60, 67, 79, 91], x1: [36, 48, 60, 67, 79, 91] },
        mark: true,
        print: (z) =>
          Array.from({ length: cache.cols * cache.rows }, (_, i) => {
            const col = i % cache.cols;
            const row = Math.floor(i / cache.cols);
            return el("path", {
              class: "cell",
              "data-cell": i,
              "data-on": i < lit ? "" : undefined,
              d: rect(cam, cache.x + 6 + col * 7.6, cache.y + 6 + row * 8.4, 5.6, 6.6, z),
            });
          }).join(""),
      }),
    );
    scene.part(
      { "data-k": "db", "data-heat": "", style: `--heat:${dbHeat(caching(lit).hit).toFixed(2)}` },
      (part) =>
        server(part, {
          x: db.x,
          y: db.y,
          w: db.w,
          d: db.d,
          legs: { x0: [44, 52, 60, 67, 76, 84], x1: [44, 52, 60, 67, 76, 84] },
          lamp: false,
        }),
    );
    can(scene, 190, 114, 5, TOP, 11);
    can(scene, 204, 114, 5, TOP, 11);
    scatter(scene, [
      [100, 8, "x"],
      [160, 8, "x"],
      [36, 30, "y"],
    ]);
  });
}

/** Chapter 3, many machines: a load balancer fans one trace out to up to six servers. */
export function fleetFigure(label: string, servers: number): BuiltFigure {
  const L = FLEET_LAYOUT;
  return boardFigure("many-machines", label, { w: 206, d: 166 }, (scene) => {
    const cam = scene.cam;
    bench(scene, {
      w: 206,
      d: 166,
      label: [10, 138],
      print: (z) =>
        traces(cam, [L.in, L.out], z) +
        traces(cam, L.routes, z) +
        traces(
          cam,
          [
            [
              [194, 10],
              [194, 156],
            ],
            ...L.rows.map((y): Vec2[] => [
              [189.2, y],
              [194, y],
            ]),
          ],
          z,
          "tr-thin",
        ) +
        L.rows
          .map((y) =>
            footprint(cam, { x: L.server.x, y: y - 10, w: L.server.w, d: L.server.d, legs: 3 }, z),
          )
          .join("") +
        marks(),
    });
    entry(scene, 4, 77, [81.5, 88.5]);
    scene.part({ "data-k": "lb" }, (part) =>
      server(part, {
        x: L.lb.x,
        y: L.lb.y,
        w: L.lb.w,
        d: L.lb.d,
        legs: { x0: [81.5, 88.5], x1: L.lb.legs },
        lamp: false,
      }),
    );
    const warm = Math.min(1, fleet(servers).util).toFixed(2);
    L.rows.forEach((y, i) => {
      // Every slot has its server; the ones past the count wait off the board.
      const style = `--heat:${warm}${i < servers ? "" : ";display:none"}`;
      scene.part({ "data-k": `server-${i}`, "data-heat": "", style }, (part) =>
        server(part, {
          x: L.server.x,
          y: y - 10,
          w: L.server.w,
          d: L.server.d,
          legs: { x0: [y - 6, y, y + 6], x1: [y - 6, y, y + 6] },
        }),
      );
    });
    can(scene, 30, 20, 5, TOP, 11);
    scene.solid(chamfer(184, 2, 14, 6, 1), TOP, 3, { material: "chip" });
    scatter(scene, [
      [56, 40, "x"],
      [56, 118, "x"],
      [110, 150, "x"],
    ]);
  });
}

/** Chapter 4, queues: a producer, a twelve-slot FIFO and up to five workers. */
export function queueFigure(label: string, workers: number): BuiltFigure {
  const L = QUEUE_LAYOUT;
  const filled = Math.round(queueSteady(workers) / (QUEUE.room / L.fifo.cells));
  return boardFigure("queues", label, { w: 270, d: 156 }, (scene) => {
    const cam = scene.cam;
    const { fifo, producer, worker } = L;
    bench(scene, {
      w: 270,
      d: 156,
      label: [10, 128],
      print: (z) =>
        traces(cam, [L.feed, ...L.routes], z) +
        L.rows
          .map((y) =>
            footprint(
              cam,
              { x: worker.x, y: y - worker.d / 2, w: worker.w, d: worker.d, legs: 2 },
              z,
            ),
          )
          .join("") +
        marks(),
    });
    scene.part({ "data-k": "producer", "data-heat": "", style: "--heat:0" }, (part) =>
      server(part, { ...producer, legs: { x0: [62, 82], x1: [66, 72, 78] } }),
    );
    scene.part({ "data-k": "fifo" }, (part) =>
      chip(part, {
        ...fifo,
        z: TOP,
        h: 4,
        cut: 2.5,
        legs: { x0: [66, 72, 78], x1: L.legs },
        mark: true,
        print: (z) =>
          Array.from({ length: fifo.cells }, (_, i) =>
            el("path", {
              class: "seg",
              "data-q": "fifo",
              "data-on": i < filled ? "" : undefined,
              d: rect(cam, fifo.x + 6 + i * 7.4, fifo.y + 6, 5.4, fifo.d - 12, z),
            }),
          ).join(""),
      }),
    );
    const busy = Math.min(1, QUEUE.rate / (workers * QUEUE.perWorker)).toFixed(2);
    L.rows.forEach((y, i) => {
      const style = `--heat:${busy}${i < workers ? "" : ";display:none"}`;
      scene.part({ "data-k": `worker-${i}`, "data-heat": "", style }, (part) =>
        server(part, {
          x: worker.x,
          y: y - worker.d / 2,
          w: worker.w,
          d: worker.d,
          legs: { x0: [y - 5, y, y + 5], x1: [y - 5, y + 5] },
        }),
      );
    });
    can(scene, 30, 20, 5, TOP, 11);
    can(scene, 118, 120, 5, TOP, 11);
    scatter(scene, [
      [60, 30, "x"],
      [100, 40, "x"],
      [140, 104, "x"],
    ]);
  });
}

/** Chapter 5, failure: three replicas, each on its own power island (a failure domain). */
export function failureFigure(label: string): BuiltFigure {
  const L = FAILURE_LAYOUT;
  return boardFigure("failure", label, { w: 236, d: 164 }, (scene) => {
    const cam = scene.cam;
    const { replica } = L;
    bench(scene, {
      w: 236,
      d: 164,
      label: [10, 136],
      print: (z) =>
        L.rows
          .map(
            (y) =>
              el("path", {
                class: "tr-pour",
                d: onFloor(cam, chamfer(130, y - 25, 98, 46, 4), z, true),
              }) +
              el("path", {
                class: "silk",
                d: onFloor(cam, chamfer(128, y - 27, 102, 50, 5), z, true),
              }),
          )
          .join("") +
        traces(cam, [L.in, L.out], z) +
        L.routes
          .map((route, i) => el("path", { class: "tr", "data-route": i, d: trace(cam, route, z) }))
          .join("") +
        traces(
          cam,
          L.rows.flatMap((y): Vec2[][] => [
            [
              [193.2, y],
              [204, y],
            ],
          ]),
          z,
          "tr-thin",
        ) +
        marks(),
    });
    entry(scene, 4, 77, [81.5, 88.5]);
    scene.part({ "data-k": "lb" }, (part) =>
      server(part, { ...L.lb, legs: { x0: [81.5, 88.5], x1: L.lb.legs }, lamp: false }),
    );
    L.rows.forEach((y, i) => {
      scene.part({ "data-k": `replica-${i}` }, (part) =>
        server(part, {
          x: replica.x,
          y: y - replica.d / 2,
          w: replica.w,
          d: replica.d,
          legs: { x0: [y - 8, y, y + 8], x1: [y - 8, y, y + 8] },
          crack: true,
        }),
      );
      // Each island has its own regulator and fuse.
      chip(scene, {
        x: 204,
        y: y - 9,
        w: 12,
        d: 10,
        z: TOP,
        h: 2.4,
        cut: 1,
        legs: { x0: 2, x1: 2 },
      });
      can(scene, 212, y + 12, 4, TOP, 9);
    });
    scatter(scene, [
      [56, 44, "x"],
      [56, 118, "x"],
      [110, 30, "x"],
    ]);
  });
}

/** Chapter 6, copies: a primary, a near replica and a far one at the end of a delay line. */
export function copiesFigure(label: string, quorum: number): BuiltFigure {
  const L = COPIES_LAYOUT;
  return boardFigure("copies", label, { w: 256, d: 170 }, (scene) => {
    const cam = scene.cam;
    const { primary, near, far } = L;
    bench(scene, {
      w: 256,
      d: 170,
      label: [10, 30],
      print: (z) =>
        traces(cam, [L.in, L.out, L.nearRoute, L.farRoute], z) +
        el("path", {
          class: "silk",
          d: onFloor(cam, chamfer(108, 98, 104, 64, 3), z, true),
        }) +
        marks(),
    });
    entry(scene, 4, 92, [96.5, 103.5]);
    const top = TOP + 3;
    const quorumMarks = [0, 1, 2]
      .map((i) =>
        el("path", {
          class: "seg",
          "data-q": "quorum",
          "data-on": i < quorum ? "" : undefined,
          d: onSide(cam, { axis: "y", at: primary.y + primary.d }, [
            [primary.x + 8 + i * 8, TOP + 0.6],
            [primary.x + 14 + i * 8, TOP + 0.6],
            [primary.x + 14 + i * 8, top - 0.6],
            [primary.x + 8 + i * 8, top - 0.6],
          ]),
        }),
      )
      .join("");
    scene.part({ "data-k": "primary" }, (part) =>
      chip(part, {
        ...primary,
        z: TOP,
        h: 3,
        cut: 2.5,
        legs: { x0: [96.5, 103.5], x1: [82, 118] },
        mark: true,
        side: quorumMarks,
        lid: { inset: 10, h: 1.6 },
        print: (z) =>
          el("path", {
            class: "fx-lamp",
            "data-lamp": "commit",
            d: rect(cam, primary.x + primary.w - 18, primary.y + primary.d - 15, 6, 3, z),
          }),
      }),
    );
    scene.part({ "data-k": "near" }, (part) =>
      server(part, { ...near, legs: { x0: [47, 53, 59], x1: [47, 59] } }),
    );
    scene.part({ "data-k": "far" }, (part) =>
      server(part, { ...far, legs: { x0: [137, 143, 149], x1: [137, 149] } }),
    );
    can(scene, 30, 20, 5, TOP, 11);
    scatter(scene, [
      [60, 60, "x"],
      [60, 140, "x"],
      [190, 30, "x"],
    ]);
  });
}

/** Chapter 7, partitions: a router sends each key to one of four shards. */
export function shardsFigure(label: string, skew: number): BuiltFigure {
  const L = SHARDS_LAYOUT;
  const loads = shardLoads(skew);
  return boardFigure("partitions", label, { w: 206, d: 166 }, (scene) => {
    const cam = scene.cam;
    const { shard } = L;
    bench(scene, {
      w: 206,
      d: 166,
      label: [10, 138],
      print: (z) => traces(cam, [L.in, L.out, ...L.routes], z) + marks(),
    });
    entry(scene, 4, 77, [81.5, 88.5]);
    scene.part({ "data-k": "router" }, (part) =>
      server(part, { ...L.router, legs: { x0: [81.5, 88.5], x1: L.router.legs }, lamp: false }),
    );
    L.rows.forEach((y, i) => {
      const heat = shardHeat(loads[i] ?? 0);
      scene.part(
        { "data-k": `shard-${i}`, "data-heat": "", style: `--heat:${heat.toFixed(2)}` },
        (part) =>
          server(part, {
            x: shard.x,
            y: y - shard.d / 2,
            w: shard.w,
            d: shard.d,
            legs: { x0: [y - 7, y, y + 7], x1: [y - 7, y + 7] },
          }),
      );
    });
    can(scene, 196, 20, 5, TOP, 11);
    scatter(scene, [
      [56, 40, "x"],
      [56, 122, "x"],
      [110, 152, "x"],
    ]);
  });
}
