import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import type { Vec2 } from "../iso";
import {
  cellTone,
  checkAt,
  DETECT_DEFAULT,
  DETECT_SETS,
  type DetectSet,
  detectLanes,
  ENTRIES,
  hasChecks,
  DETECT_LAYOUT as L,
  postureAt,
  rulerCell,
} from "../models/detect";
import { setAttrs, setRef } from "../models/sets";
import { can, chip, rect } from "../parts";
import type { Scene } from "../scene";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";
import { bench, entry, scatter, TOP, traces } from "./common";

const W = 520;

type Box = { x: number; y: number; w: number; d: number };

/** Five octilinear segments across a top face. */
function crackPoints({ x, y, w, d }: Box): Vec2[] {
  return [
    [x, y + d * 0.25],
    [x + w * 0.22, y + d * 0.25],
    [x + w * 0.22 + d * 0.25, y + d * 0.5],
    [x + w * 0.58, y + d * 0.5],
    [x + w * 0.58 + d * 0.25, y + d * 0.75],
    [x + w, y + d * 0.75],
  ];
}

/**
 * A target: a hosted provider (a plastic package), a server with a lid, or a store with a
 * lid and a well. The primary carries a crack and a lamp the live code drives.
 */
function target(
  scene: Scene,
  kind: DetectSet["target"],
  box: Box,
  legs: readonly number[],
  primary: { down: boolean } | null,
) {
  const cam = scene.cam;
  const { x, y, w, d } = box;
  const inset = kind === "outside" ? 0 : 7;
  const top: Box = {
    x: x + inset + 3,
    y: y + inset + 3,
    w: w - 2 * inset - 6,
    d: d - 2 * inset - 6,
  };
  const marks = (z: number) =>
    (kind === "server"
      ? ""
      : el("path", {
          class: "silk",
          d: onFloor(cam, chamfer(top.x, top.y, top.w, top.d, 1.5), z, true),
        })) +
    el("path", {
      class: "fx-lamp",
      "data-lamp": "",
      ...(primary ? { "data-k": "plamp", "data-state": primary.down ? "off" : undefined } : {}),
      d: rect(cam, x + w - inset - 9, y + d - inset - 6, 4, 2.6, z),
    }) +
    (primary
      ? el("path", {
          class: "crack",
          "data-k": "crack",
          pathLength: 1,
          "stroke-dasharray": primary.down ? undefined : "0 1",
          d: onFloor(cam, crackPoints(top), z),
        })
      : "");
  chip(scene, {
    x,
    y,
    w,
    d,
    z: TOP,
    h: kind === "outside" ? 4 : 3,
    cut: 3,
    material: kind === "outside" ? "plastic" : "chip",
    legs: { x0: legs },
    mark: true,
    ...(inset ? { lid: { inset, h: 1.6 } } : {}),
    print: marks,
  });
}

/**
 * Failure detection on a board: a client, a router (or a cache), a primary and a backup, and
 * a ruler of time cells along the front edge. Gold pads over the ruler are health checks; a
 * failed check is gray. Hot cells are time when requests fail; half-hot cells, time when some
 * fail; gold cells, time when a cache answers with a stale copy. The still frame shows the
 * whole run and the parts during the fault, in the set's start mode.
 */
export function detectFigure(label: string, input?: unknown): BuiltFigure {
  const ref = setRef(input, DETECT_SETS, DETECT_DEFAULT);
  const set = DETECT_SETS[ref.id] as DetectSet;
  const mode = set.modes[ref.mode] ?? set.modes[1];
  const posture = postureAt(set, ref.mode, set.still);
  const { board, router, ruler } = L;
  const extremes = corners(0, 0, board.w, board.d, 0, TOP + 9);
  const view = { pad: 8 };
  const H = fitHeight(extremes, W, view);
  const scene = stage(extremes, W, H, view);
  const cam = scene.cam;
  const lanes = detectLanes(set);
  const switching = set.plan === "switch";
  const pitch = ruler.w / set.cells;

  const routes = (z: number) => {
    let text = traces(cam, [lanes.in, lanes.out], z);
    if (switching) {
      const on = (name: "up" | "down") =>
        posture.route === "split" || posture.route === (name === "up" ? "primary" : "backup");
      text += el("path", {
        class: "tr",
        "data-route": "up",
        "data-on": on("up") ? "" : undefined,
        d: onFloor(cam, lanes.up, z) + onFloor(cam, lanes.upBack, z),
      });
      text += el("path", {
        class: "tr",
        "data-route": "down",
        "data-on": on("down") ? "" : undefined,
        d: onFloor(cam, lanes.down, z) + onFloor(cam, lanes.downBack, z),
      });
    } else {
      text += traces(cam, [lanes.up, lanes.upBack], z);
      // The cache footprint: an outline and bare pads, seen when the cache is off the path.
      text += el("path", {
        class: "silk",
        d: onFloor(
          cam,
          chamfer(router.x - 5, router.y - 2.5, router.w + 10, router.d + 5, 2),
          z,
          true,
        ),
      });
      text += [L.req, L.resp]
        .flatMap((y) => [
          el("path", { class: "pd-bare", d: rect(cam, router.x - 3.6, y - 1.2, 4, 2.4, z) }),
          el("path", {
            class: "pd-bare",
            d: rect(cam, router.x + router.w - 0.4, y - 1.2, 4, 2.4, z),
          }),
        ])
        .join("");
    }
    return text;
  };

  const rulerMarks = (z: number) => {
    const top = hasChecks(set) ? ruler.pads - 4 : ruler.y - 4;
    let text = el("path", {
      class: "silk",
      d: onFloor(
        cam,
        chamfer(ruler.x - 4, top, ruler.w + 8, ruler.y + ruler.d + 4 - top, 2),
        z,
        true,
      ),
    });
    for (let i = 0; i < set.cells; i++) {
      const box = rulerCell(set, i);
      const tone = cellTone(set, ref.mode, i);
      text += el("path", {
        class: "dt-c",
        "data-tc": i,
        "data-hot": tone === "hot" ? "" : undefined,
        "data-part": tone === "part" ? "" : undefined,
        "data-stale": tone === "stale" ? "" : undefined,
        d: rect(cam, box.x, box.y, box.w, box.d, z, 0.5),
      });
      if (hasChecks(set)) {
        const check = checkAt(set, ref.mode, i);
        const size = Math.min(2.6, pitch - 1.2);
        text += el("path", {
          class: "dt-k",
          "data-ck": i,
          "data-on": check === "check" ? "" : undefined,
          "data-fail": check === "failed" ? "" : undefined,
          d: rect(cam, box.x + box.w / 2 - size / 2, ruler.pads - size / 2, size, size, z, 0.3),
        });
      }
    }
    if (set.limit) {
      const x = ruler.x + (set.fault + set.limit / set.step) * pitch;
      text += el("path", {
        class: "dt-l",
        d: onFloor(
          cam,
          [
            [x, top - 2],
            [x, ruler.y + ruler.d + 2],
          ],
          z,
        ),
      });
    }
    return text;
  };

  bench(scene, {
    w: board.w,
    d: board.d,
    label: [8, 64],
    print: (z) => routes(z) + rulerMarks(z) + el("g", { "data-k": "marks" }),
  });
  entry(scene, L.entry.x, L.entry.y, [L.req, L.resp]);

  if (switching) {
    chip(scene, {
      ...router,
      z: TOP,
      h: 3.5,
      cut: 3,
      legs: { x0: [L.req, L.resp], x1: [...L.up, ...L.down] },
      mark: true,
      print: (z) =>
        el("path", {
          class: "silk",
          d: onFloor(
            cam,
            [
              [router.x + 8, (L.req + L.resp) / 2],
              [router.x + 14, (L.req + L.resp) / 2],
              [router.x + 22, L.up[0] + 3],
            ],
            z,
          ),
        }) +
        el("path", {
          class: "silk",
          d: onFloor(
            cam,
            [
              [router.x + 14, (L.req + L.resp) / 2],
              [router.x + 22, L.down[1] - 3],
            ],
            z,
          ),
        }) +
        (["up", "down"] as const)
          .map((name) =>
            el("path", {
              class: "dt-r",
              "data-r": name,
              "data-on":
                posture.route === "split" ||
                posture.route === (name === "up" ? "primary" : "backup")
                  ? ""
                  : undefined,
              d: rect(
                cam,
                router.x + router.w - 9,
                (name === "up" ? L.up[0] + 3 : L.down[1] - 3) - 2,
                5,
                4,
                z,
                0.6,
              ),
            }),
          )
          .join(""),
    });
  } else {
    scene.part({ "data-k": "cache", style: mode.cache ? undefined : "display:none" }, (part) =>
      chip(part, {
        ...router,
        z: TOP,
        h: 3.5,
        cut: 3,
        legs: { x0: [L.req, L.resp], x1: [L.req, L.resp] },
        mark: true,
        print: (z) => {
          const cols = ENTRIES / 2;
          const gap = 1.2;
          const x0 = router.x + 8;
          const y0 = router.y + 7;
          const cw = (router.w - 12 - gap * (cols - 1)) / cols;
          const cd = (router.d - 12 - gap) / 2;
          return posture.entries
            .map((tone, k) =>
              el("path", {
                class: "dt-e",
                "data-e": k,
                "data-on": tone === "on" ? "" : undefined,
                "data-stale": tone === "stale" ? "" : undefined,
                "data-hot": tone === "hot" ? "" : undefined,
                d: rect(
                  cam,
                  x0 + (k % cols) * (cw + gap),
                  y0 + Math.floor(k / cols) * (cd + gap),
                  cw,
                  cd,
                  z,
                  0.4,
                ),
              }),
            )
            .join("");
        },
      }),
    );
  }

  const primaryBox = switching ? L.primary : L.source;
  const primaryLegs = switching
    ? [L.primary.y + L.primary.d / 2 - 3, L.primary.y + L.primary.d / 2 + 3]
    : [L.req, L.resp];
  scene.part({ "data-k": "primary", "data-state": posture.down ? "failed" : undefined }, (part) =>
    target(part, set.target, primaryBox, primaryLegs, { down: posture.down }),
  );
  if (switching)
    scene.part({ "data-k": "backup" }, (part) =>
      target(
        part,
        set.target,
        L.backup,
        [L.backup.y + L.backup.d / 2 - 3, L.backup.y + L.backup.d / 2 + 3],
        null,
      ),
    );
  can(scene, 214, 48, 4.5, TOP, 10);
  scatter(
    scene,
    switching
      ? [
          [40, 22, "x"],
          [120, 84, "x"],
          [214, 76, "y"],
        ]
      : [
          [40, 22, "x"],
          [166, 16, "x"],
          [168, 78, "x"],
          [214, 76, "y"],
        ],
  );
  return figureSvg("detect", scene, W, H, label, scene.render(), "", setAttrs(ref));
}
