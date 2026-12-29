import { type Camera, lightFloor, project, towardViewer, type Vec2, type Vec3 } from "./iso";
import { pathOf } from "./svg";

/** A floor outline, counter-clockwise (x right, y up in plan view). */
export type Plan = Vec2[];

/** An axis-aligned world box. Depth order uses it. */
export interface Box {
  x0: number;
  x1: number;
  y0: number;
  y1: number;
  z0: number;
  z1: number;
}

/** Tones of a side face: 0 faces the light, 3 faces away. */
export type SideTone = 0 | 1 | 2 | 3;

export interface Face {
  d: string;
  tone: SideTone | "top" | "outline";
  /** Facets of a round part carry no edge stroke; one outline follows them. */
  bare?: boolean;
}

export interface Prism {
  faces: Face[];
  box: Box;
  /** The visible outline in the view box, for hit areas and bounds. */
  hull: Vec2[];
}

function area(plan: readonly Vec2[]): number {
  let sum = 0;
  for (let i = 0; i < plan.length; i++) {
    const a = plan[i] as Vec2;
    const b = plan[(i + 1) % plan.length] as Vec2;
    sum += a[0] * b[1] - b[0] * a[1];
  }
  return sum / 2;
}

/** The same outline, counter-clockwise. */
export function ccw(plan: readonly Vec2[]): Plan {
  return area(plan) < 0 ? [...plan].reverse() : [...plan];
}

/** A rectangle with 45 degree cuts of size `cut` at the corners (a chip package outline). */
export function chamfer(x: number, y: number, w: number, d: number, cut = 0): Plan {
  const c = Math.max(0, Math.min(cut, w / 2, d / 2));
  if (c === 0)
    return [
      [x, y],
      [x + w, y],
      [x + w, y + d],
      [x, y + d],
    ];
  return [
    [x + c, y],
    [x + w - c, y],
    [x + w, y + c],
    [x + w, y + d - c],
    [x + w - c, y + d],
    [x + c, y + d],
    [x, y + d - c],
    [x, y + c],
  ];
}

/** A regular polygon around a center (round parts: cans, posts, standoffs). */
export function circle(cx: number, cy: number, r: number, sides = 16): Plan {
  const points: Vec2[] = [];
  for (let i = 0; i < sides; i++) {
    const a = ((i + 0.5) / sides) * Math.PI * 2;
    points.push([cx + Math.cos(a) * r, cy + Math.sin(a) * r]);
  }
  return points;
}

/** Bounds of a plan, as x, y, w, d. */
export function bounds(plan: readonly Vec2[]) {
  let x0 = Number.POSITIVE_INFINITY;
  let y0 = Number.POSITIVE_INFINITY;
  let x1 = Number.NEGATIVE_INFINITY;
  let y1 = Number.NEGATIVE_INFINITY;
  for (const [x, y] of plan) {
    x0 = Math.min(x0, x);
    y0 = Math.min(y0, y);
    x1 = Math.max(x1, x);
    y1 = Math.max(y1, y);
  }
  return { x0, y0, x1, y1 };
}

/** Convex hull of view-box points (monotone chain). */
export function hullOf(points: readonly Vec2[]): Vec2[] {
  const sorted = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  if (sorted.length < 3) return sorted;
  const cross = (o: Vec2, a: Vec2, b: Vec2) =>
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const lower: Vec2[] = [];
  for (const p of sorted) {
    while (
      lower.length >= 2 &&
      cross(lower[lower.length - 2] as Vec2, lower[lower.length - 1] as Vec2, p) <= 0
    )
      lower.pop();
    lower.push(p);
  }
  const upper: Vec2[] = [];
  for (let i = sorted.length - 1; i >= 0; i--) {
    const p = sorted[i] as Vec2;
    while (
      upper.length >= 2 &&
      cross(upper[upper.length - 2] as Vec2, upper[upper.length - 1] as Vec2, p) <= 0
    )
      upper.pop();
    upper.push(p);
  }
  return [...lower.slice(0, -1), ...upper.slice(0, -1)];
}

/** Tone bucket for a side face from the dot product of its normal and the light. */
export function sideTone(light: number): SideTone {
  if (light > 0.3) return 0;
  if (light > -0.45) return 1;
  if (light > -0.8) return 2;
  return 3;
}

export interface PrismOptions {
  /**
   * `faces`: each visible side face with its own tone (default).
   * `body`: one silhouette in tone 1 under the top face, for small parts (fewer paths).
   */
  sides?: "faces" | "body";
}

/** Plans with more corners than this are round: tone bands without edges, plus one outline. */
const ROUND = 10;

/**
 * A plan extruded from `z` up by `h`. Returns the visible side faces (with a tone by
 * facing) and the top face, in paint order.
 */
export function prism(
  cam: Camera,
  outline: readonly Vec2[],
  z: number,
  h: number,
  options: PrismOptions = {},
): Prism {
  const plan = ccw(outline);
  const view = towardViewer(cam);
  const light = lightFloor(cam);
  const z1 = z + h;
  const bottom = plan.map(([x, y]) => project(cam, [x, y, z]));
  const top = plan.map(([x, y]) => project(cam, [x, y, z1]));
  const hull = hullOf([...bottom, ...top]);
  const faces: Face[] = [];
  if (h > 0) {
    if (options.sides === "body") faces.push({ d: pathOf(hull, true), tone: 1 });
    else {
      const visible: { i: number; tone: SideTone; facing: number }[] = [];
      for (let i = 0; i < plan.length; i++) {
        const a = plan[i] as Vec2;
        const b = plan[(i + 1) % plan.length] as Vec2;
        const dx = b[0] - a[0];
        const dy = b[1] - a[1];
        const length = Math.hypot(dx, dy);
        if (length < 1e-6) continue;
        const nx = dy / length;
        const ny = -dx / length;
        const facing = nx * view[0] + ny * view[1];
        if (facing <= 1e-3) continue;
        visible.push({ i, tone: sideTone(nx * light[0] + ny * light[1]), facing });
      }
      const n = plan.length;
      const strip = (from: number, count: number) => {
        const lower: Vec2[] = [];
        const upper: Vec2[] = [];
        for (let k = 0; k <= count; k++) {
          lower.push(bottom[(from + k) % n] as Vec2);
          upper.push(top[(from + k) % n] as Vec2);
        }
        return pathOf([...lower, ...upper.reverse()], true);
      };
      if (n > ROUND) {
        // Round part: one fill under the facets hides hairline seams; facets of one tone
        // merge into one band; one outline follows the silhouette.
        faces.push({ d: pathOf(hull, true), tone: 2, bare: true });
        const runs: { from: number; count: number; tone: SideTone }[] = [];
        for (const face of visible) {
          const last = runs[runs.length - 1];
          if (last && last.tone === face.tone && (last.from + last.count) % n === face.i)
            last.count += 1;
          else runs.push({ from: face.i, count: 1, tone: face.tone });
        }
        // The visible facets can wrap past index 0: join the last run to the first.
        const first = runs[0];
        const last = runs[runs.length - 1];
        if (runs.length > 1 && first && last && last.tone === first.tone)
          if ((last.from + last.count) % n === first.from) {
            last.count += first.count;
            runs.shift();
          }
        for (const run of runs)
          if (run.tone !== 2)
            faces.push({ d: strip(run.from, run.count), tone: run.tone, bare: true });
        faces.push({ d: pathOf(top, true), tone: "top" });
        faces.push({ d: pathOf(hull, true), tone: "outline" });
        const { x0, y0, x1, y1 } = bounds(plan);
        return { faces, box: { x0, x1, y0, y1, z0: z, z1 }, hull };
      }
      // Faces of a convex prism do not overlap; order only matters for the shared edges.
      visible.sort((p, q) => p.facing - q.facing);
      for (const face of visible) faces.push({ d: strip(face.i, 1), tone: face.tone });
    }
  }
  faces.push({ d: pathOf(top, true), tone: "top" });
  const { x0, y0, x1, y1 } = bounds(plan);
  return { faces, box: { x0, x1, y0, y1, z0: z, z1 }, hull };
}

/** A polyline on a horizontal surface at height `z`. */
export function onFloor(cam: Camera, points: readonly Vec2[], z: number, closed = false): string {
  return pathOf(
    points.map(([x, y]) => project(cam, [x, y, z])),
    closed,
  );
}

/** A polyline through world points. */
export function line3(cam: Camera, points: readonly Vec3[], closed = false): string {
  return pathOf(
    points.map((p) => project(cam, p)),
    closed,
  );
}

/**
 * A polygon on the +x or +y side face of a box, given in face coordinates (u along the
 * face, v up). Used for marks printed on a side: queue segments, drive bays, ports.
 */
export function onSide(
  cam: Camera,
  face: { axis: "x" | "y"; at: number },
  points: readonly Vec2[],
): string {
  return pathOf(
    points.map(([u, v]) => project(cam, face.axis === "x" ? [face.at, u, v] : [u, face.at, v])),
    true,
  );
}
