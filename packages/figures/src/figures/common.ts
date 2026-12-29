import type { Camera, Vec2 } from "../iso";
import { board, chip, disc, rect, smd, trace } from "../parts";
import type { Scene } from "../scene";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";

import { TOP } from "./layouts";

export { TOP };

/**
 * An octilinear route from `a` to `b` that leaves along +x: a straight run to `bend`, a 45
 * degree leg to the target row, then straight on.
 */
export function octi(a: Vec2, b: Vec2, bend: number): Vec2[] {
  const dy = b[1] - a[1];
  if (Math.abs(dy) < 0.01) return [a, b];
  const knee = Math.min(bend, b[0] - Math.abs(dy));
  return [a, [knee, a[1]], [knee + Math.abs(dy), b[1]], b];
}

/** The board world for a chapter figure: a board on standoffs with a label block. */
export function bench(
  scene: Scene,
  o: { w: number; d: number; print: (z: number) => string; label?: Vec2 },
) {
  const cam = scene.cam;
  const [lx, ly] = o.label ?? [10, o.d - 26];
  board(scene, {
    x: 0,
    y: 0,
    w: o.w,
    d: o.d,
    z: TOP,
    thick: 3,
    cut: 6,
    holes: 7,
    stand: 7,
    print: (z) =>
      el("path", {
        class: "silk",
        d:
          onFloor(cam, chamfer(lx, ly, 34, 18, 1.5), z, true) +
          onFloor(
            cam,
            [
              [lx + 3, ly + 5],
              [lx + 24, ly + 5],
            ],
            z,
          ) +
          onFloor(
            cam,
            [
              [lx + 3, ly + 9.5],
              [lx + 30, ly + 9.5],
            ],
            z,
          ) +
          onFloor(
            cam,
            [
              [lx + 3, ly + 14],
              [lx + 18, ly + 14],
            ],
            z,
          ),
      }) + o.print(z),
  });
}

/** A server package: legs, body, metal lid, pin-1 mark and a status lamp. */
export function server(
  scene: Scene,
  o: {
    x: number;
    y: number;
    w: number;
    d: number;
    legs?: number | Partial<Record<"x0" | "x1" | "y0" | "y1", readonly number[]>>;
    lamp?: boolean;
    lid?: boolean;
    /** A crack across the lid, drawn by the live code when the part fails. */
    crack?: boolean;
    /** More marks on the lid (a version pad, a token cell). */
    print?: (z: number) => string;
  },
) {
  const cam = scene.cam;
  const legs = o.legs ?? 3;
  const inset = o.lid === false ? 0 : Math.round(Math.min(o.w, o.d) * 0.2);
  chip(scene, {
    x: o.x,
    y: o.y,
    w: o.w,
    d: o.d,
    z: TOP,
    h: 3,
    cut: 2.5,
    legs: typeof legs === "number" ? { x0: legs, x1: legs } : legs,
    mark: true,
    ...(inset ? { lid: { inset, h: 1.6 } } : {}),
    print: (z) => {
      const lamp =
        (o.lamp === false
          ? ""
          : el("path", {
              class: "fx-lamp",
              "data-lamp": "",
              d: rect(cam, o.x + o.w - inset - 6.5, o.y + o.d - inset - 5, 4, 2.6, z),
            })) + (o.print?.(z) ?? "");
      if (!o.crack) return lamp;
      // Five octilinear segments across the lid.
      const x0 = o.x + inset + 2;
      const y0 = o.y + inset + 2;
      const w = o.w - 2 * inset - 4;
      const d = o.d - 2 * inset - 4;
      const points: Vec2[] = [
        [x0, y0 + d * 0.2],
        [x0 + w * 0.25, y0 + d * 0.2],
        [x0 + w * 0.25 + d * 0.3, y0 + d * 0.5],
        [x0 + w * 0.6, y0 + d * 0.5],
        [x0 + w * 0.6 + d * 0.3, y0 + d * 0.8],
        [x0 + w, y0 + d * 0.8],
      ];
      return (
        lamp +
        el("path", {
          class: "crack",
          "data-k": "crack",
          pathLength: 1,
          "stroke-dasharray": "0 1",
          d: onFloor(cam, points, z),
        })
      );
    },
  });
}

/** An empty footprint: bare pads and a silkscreen outline, where a part can land. */
export function footprint(
  cam: Camera,
  o: { x: number; y: number; w: number; d: number; legs?: number },
  z: number,
): string {
  const legs = o.legs ?? 3;
  const cut = 2.5;
  let pads = "";
  for (let i = 0; i < legs; i++) {
    const y = o.y + cut + ((i + 0.5) * (o.d - 2 * cut)) / legs;
    pads += el("path", { class: "pd-bare", d: rect(cam, o.x - 3.6, y - 1.2, 4, 2.4, z) });
    pads += el("path", { class: "pd-bare", d: rect(cam, o.x + o.w - 0.4, y - 1.2, 4, 2.4, z) });
  }
  return (
    el("path", {
      class: "silk",
      d: onFloor(cam, chamfer(o.x - 5, o.y - 2.5, o.w + 10, o.d + 5, 2), z, true),
    }) + pads
  );
}

/** An entry connector at the board edge where requests come in (a network cage). */
export function entry(scene: Scene, x: number, y: number, legs: readonly number[], w = 26, d = 16) {
  const cam = scene.cam;
  chip(scene, {
    x,
    y,
    w,
    d,
    z: TOP,
    h: 11,
    cut: 1,
    material: "metal",
    legs: { x1: legs },
    print: (z) =>
      el("path", {
        class: "silk",
        d: onFloor(
          cam,
          [
            [x + 5, y],
            [x + 5, y + d],
          ],
          z,
        ),
      }) +
      el("path", { class: "fx-lamp", d: rect(cam, x + 1.5, y + 3, 2.4, 4, z) }) +
      el("path", { class: "fx-lamp", d: rect(cam, x + 1.5, y + d - 7, 2.4, 4, z) }),
  });
}

/** A few small parts that make a board read as real: decoupling parts and vias. */
export function scatter(scene: Scene, points: readonly [number, number, "x" | "y"][]) {
  for (const [x, y, along] of points) smd(scene, x, y, TOP, along);
}

export function traces(cam: Camera, routes: readonly Vec2[][], z: number, cls = "tr"): string {
  return el("path", { class: cls, d: routes.map((points) => trace(cam, points, z)).join("") });
}

/** A track for marks: an invisible path the live code reads from world points. */
export function viaRing(cam: Camera, x: number, y: number, z: number) {
  return el("path", { class: "via", d: disc(cam, x, y, 1.3, z, 10) });
}

/** Routes from source legs to target legs, one per pair, bending at `bend`. */
export function fan(from: readonly Vec2[], to: readonly Vec2[], bend: number): Vec2[][] {
  return from.map((a, i) => octi(a, to[i] ?? a, bend));
}
