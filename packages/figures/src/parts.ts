import { type Camera, project, type Vec2 } from "./iso";
import type { Scene } from "./scene";
import { chamfer, circle, onFloor, onSide } from "./solid";
import { type Attrs, el, pathOf } from "./svg";

/**
 * The parts library: board-world objects built from small solids. Units are world units
 * (about one view-box unit at scale 1). Every builder adds its solids to the scene it gets;
 * wrap them in `scene.part(...)` to move or heat a whole part.
 */

/** A ring or disc lying on a horizontal surface. */
export function disc(cam: Camera, cx: number, cy: number, r: number, z: number, sides = 14) {
  return onFloor(cam, circle(cx, cy, r, sides), z, true);
}

/** A rectangle lying on a horizontal surface (pads, cells, pockets). */
export function rect(
  cam: Camera,
  x: number,
  y: number,
  w: number,
  d: number,
  z: number,
  cut = 0,
): string {
  return onFloor(cam, chamfer(x, y, w, d, cut), z, true);
}

/** A copper trace through plan points at height z. */
export function trace(cam: Camera, points: readonly Vec2[], z: number): string {
  return onFloor(cam, points, z);
}

export interface BoardOptions {
  x: number;
  y: number;
  w: number;
  d: number;
  /** Height of the top face. */
  z: number;
  thick?: number;
  cut?: number;
  /** Mounting holes and standoffs at the corners, `inset` from the edges. */
  holes?: number;
  /** Height of the standoffs under the board. */
  stand?: number;
  material?: "board" | "plate";
  attrs?: Attrs;
  /** Markup printed on the top face (traces, pads, silkscreen). */
  print?: (z: number) => string;
}

/** A circuit board on standoffs, with plated mounting holes and fiducials. */
export function board(scene: Scene, o: BoardOptions) {
  const cam = scene.cam;
  const thick = o.thick ?? 4;
  const inset = o.holes ?? 0;
  const corners: Vec2[] = inset
    ? [
        [o.x + inset, o.y + inset],
        [o.x + o.w - inset, o.y + inset],
        [o.x + o.w - inset, o.y + o.d - inset],
        [o.x + inset, o.y + o.d - inset],
      ]
    : [];
  let print = "";
  for (const [cx, cy] of corners) {
    print += el("path", { class: "pd", d: disc(cam, cx, cy, 4.6, o.z) });
    print += el("path", { class: "hole", d: disc(cam, cx, cy, 2.4, o.z) });
  }
  if (inset) {
    // Fiducials: bare copper dots the assembly camera finds.
    for (const [fx, fy] of [
      [o.x + inset + 12, o.y + o.d - inset],
      [o.x + o.w - inset, o.y + inset + 12],
    ] as const)
      print += el("path", { class: "pd", d: disc(cam, fx, fy, 1.5, o.z, 10) });
  }
  print += o.print?.(o.z) ?? "";
  scene.solid(chamfer(o.x, o.y, o.w, o.d, o.cut ?? 6), o.z - thick, thick, {
    material: o.material ?? "board",
    onTop: print,
    ...(o.attrs ? { attrs: o.attrs } : {}),
  });
  const stand = o.stand ?? 0;
  if (stand > 0)
    for (const [cx, cy] of corners) {
      scene.solid(circle(cx, cy, 3.2, 6), o.z - thick - stand, stand, { material: "metal" });
      // The screw head that holds the board to the standoff.
      scene.solid(circle(cx, cy, 3, 12), o.z, 1.4, {
        material: "metal",
        sides: "body",
        onTop: el("path", {
          class: "hole",
          d: pathOf([
            project(cam, [cx - 1.6, cy, o.z + 1.4]),
            project(cam, [cx + 1.6, cy, o.z + 1.4]),
          ]),
          style: "stroke-width:0.8",
        }),
      });
    }
}

export type Side = "x0" | "x1" | "y0" | "y1";

export interface PackageOptions {
  x: number;
  y: number;
  w: number;
  d: number;
  z: number;
  h: number;
  cut?: number;
  material?: "chip" | "plastic" | "metal" | "die";
  /** Gull-wing legs per side: a count spread evenly, or the positions along the side. */
  legs?: Partial<Record<Side, number | readonly number[]>>;
  /** A metal lid (heat spreader) inset on the top. */
  lid?: { inset: number; h: number };
  /** A pin-1 mark on the top face. */
  mark?: boolean;
  /** Extra top-face markup at the top height. */
  print?: (top: number) => string;
  /** Marks on the +x or +y side face (queue segments, ports). */
  side?: string;
}

const LEG = { w: 1.6, out: 3.2, h: 1.1 };

/** A chip package: legs, body, optional lid and pin-1 mark. */
export function chip(scene: Scene, o: PackageOptions) {
  const cam = scene.cam;
  const cut = o.cut ?? 3;
  const legs = o.legs ?? {};
  const sides: Vec2[][][] = [];
  const along = (count: number, from: number, length: number) =>
    Array.from({ length: count }, (_, i) => from + ((i + 0.5) * length) / count);
  for (const side of ["x0", "x1", "y0", "y1"] as const) {
    const spec = legs[side] ?? 0;
    if (typeof spec === "number" && !spec) continue;
    const legPlans: Vec2[][] = [];
    sides.push(legPlans);
    if (side === "x0" || side === "x1") {
      const edge = side === "x0" ? o.x - LEG.out : o.x + o.w;
      const places = typeof spec === "number" ? along(spec, o.y + cut, o.d - 2 * cut) : spec;
      for (const cy of places) legPlans.push(chamfer(edge, cy - LEG.w / 2, LEG.out, LEG.w));
    } else {
      const edge = side === "y0" ? o.y - LEG.out : o.y + o.d;
      const places = typeof spec === "number" ? along(spec, o.x + cut, o.w - 2 * cut) : spec;
      for (const cx of places) legPlans.push(chamfer(cx - LEG.w / 2, edge, LEG.w, LEG.out));
    }
  }
  for (const legPlans of sides) scene.cluster(legPlans, o.z, LEG.h, "pad");
  const top = o.z + o.h;
  let print = "";
  if (o.mark)
    print += el("path", {
      class: "pd",
      d: disc(cam, o.x + cut + 3.2, o.y + cut + 3.2, 1.6, top, 10),
    });
  if (!o.lid) print += o.print?.(top) ?? "";
  scene.solid(chamfer(o.x, o.y, o.w, o.d, cut), o.z, o.h, {
    material: o.material ?? "chip",
    onTop: print,
    ...(o.side ? { onSides: o.side } : {}),
  });
  if (o.lid) {
    const i = o.lid.inset;
    scene.solid(
      chamfer(o.x + i, o.y + i, o.w - 2 * i, o.d - 2 * i, Math.max(1, cut - 1)),
      top,
      o.lid.h,
      { material: "metal", onTop: o.print?.(top + o.lid.h) ?? "" },
    );
  }
}

/** Queue segments printed on the +y face of a package, left to right along x. */
export function queueStrip(
  cam: Camera,
  o: { x: number; w: number; face: number; z: number; h: number; count: number; key: string },
): string {
  const gap = 1.2;
  const size = (o.w - gap * (o.count + 1)) / o.count;
  let text = "";
  for (let i = 0; i < o.count; i++) {
    const u = o.x + gap + i * (size + gap);
    text += el("path", {
      class: "seg",
      "data-q": o.key,
      "data-i": i,
      d: onSide(cam, { axis: "y", at: o.face }, [
        [u, o.z],
        [u + size, o.z],
        [u + size, o.z + o.h],
        [u, o.z + o.h],
      ]),
    });
  }
  return text;
}

/** A small two-terminal part (resistor or capacitor) with metal end caps. */
export function smd(scene: Scene, x: number, y: number, z: number, along: "x" | "y" = "x") {
  const [w, d] = along === "x" ? [5, 2.6] : [2.6, 5];
  const cap = 1.2;
  if (along === "x") {
    scene.solid(chamfer(x, y, cap, d), z, 1.6, { material: "metal", sides: "body" });
    scene.solid(chamfer(x + cap, y, w - 2 * cap, d), z, 1.6, { material: "die", sides: "body" });
    scene.solid(chamfer(x + w - cap, y, cap, d), z, 1.6, { material: "metal", sides: "body" });
  } else {
    scene.solid(chamfer(x, y, w, cap), z, 1.6, { material: "metal", sides: "body" });
    scene.solid(chamfer(x, y + cap, w, d - 2 * cap), z, 1.6, { material: "die", sides: "body" });
    scene.solid(chamfer(x, y + d - cap, w, cap), z, 1.6, { material: "metal", sides: "body" });
  }
}

/** An electrolytic capacitor: a sleeved can with a scored top. */
export function can(scene: Scene, cx: number, cy: number, r: number, z: number, h: number) {
  const cam = scene.cam;
  scene.solid(circle(cx, cy, r, 18), z, h - 1.2, { material: "chip" });
  const top = z + h;
  const score = [
    pathOf([project(cam, [cx - r * 0.55, cy, top]), project(cam, [cx + r * 0.55, cy, top])]),
    pathOf([project(cam, [cx, cy - r * 0.55, top]), project(cam, [cx, cy + r * 0.55, top])]),
  ].join("");
  scene.solid(circle(cx, cy, r, 18), top - 1.2, 1.2, {
    material: "metal",
    onTop: el("path", { class: "silk", d: score }),
  });
}

/** A crystal: a low metal can with rounded ends. */
export function crystal(scene: Scene, x: number, y: number, z: number) {
  scene.solid(chamfer(x, y, 10, 4.4, 1.6), z, 3.2, { material: "metal" });
}

/** A vertical side line, for posts drawn as one stroke (antennas, vias between layers). */
export function rise(cam: Camera, x: number, y: number, z0: number, z1: number): string {
  return pathOf([project(cam, [x, y, z0]), project(cam, [x, y, z1])]);
}

/** Vias: small plated holes on a surface. */
export function vias(cam: Camera, points: readonly Vec2[], z: number): string {
  return points
    .map(([x, y]) => el("path", { class: "via", d: disc(cam, x, y, 1.3, z, 10) }))
    .join("");
}
