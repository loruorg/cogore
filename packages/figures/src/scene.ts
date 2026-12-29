import { type Camera, depth, project, type Vec2 } from "./iso";
import { type Box, bounds, type Prism, type PrismOptions, prism } from "./solid";
import { type Attrs, attrs } from "./svg";

/**
 * Materials map to tone sets in figures.css. The markup carries only class names, so every
 * color comes from the active theme.
 */
export type Material =
  | "board"
  | "plate"
  | "chip"
  | "die"
  | "metal"
  | "copper"
  | "pad"
  | "sink"
  | "plastic"
  | "glass";

export interface Item {
  box: Box;
  /** Markup of the item, already in paint order. */
  svg: string;
  /** Screen bounds, for the overlap test. */
  rect: { x0: number; y0: number; x1: number; y1: number };
  /** Items on a higher layer always paint later (marks, moving parts). */
  layer: number;
  index: number;
}

export interface SolidOptions extends PrismOptions {
  material: Material;
  /** Extra markup drawn on the top face after it (silkscreen, pads, cells). */
  onTop?: string;
  /** Extra markup on the visible side faces (queue segments, ports). */
  onSides?: string;
  /** Attributes of the solid's group (`data-k` hooks for the live code, classes). */
  attrs?: Attrs;
  layer?: number;
}

const toneClass = { top: "tp", outline: "ol", 0: "s0", 1: "s1", 2: "s2", 3: "s3" } as const;

export function solidSvg(shape: Prism, options: SolidOptions): string {
  const faces = shape.faces
    .map((face) => {
      const name = face.bare ? `${toneClass[face.tone]} nb` : toneClass[face.tone];
      const body = `<path class="${name}" d="${face.d}"/>`;
      // Side marks sit on the side faces, under the top face.
      return face.tone === "top" ? (options.onSides ?? "") + body : body;
    })
    .join("");
  const group = { ...options.attrs, class: cls(`m-${options.material}`, options.attrs?.class) };
  return `<g${attrs(group)}>${faces}${options.onTop ?? ""}</g>`;
}

const cls = (base: string, extra: unknown) => (extra ? `${base} ${String(extra)}` : base);

/** Paints items back to front. */
export class Scene {
  readonly items: Item[] = [];
  constructor(readonly cam: Camera) {}

  /** A solid from a plan, `z` and height. */
  solid(plan: readonly Vec2[], z: number, h: number, options: SolidOptions): Prism {
    const shape = prism(this.cam, plan, z, h, options);
    this.push(shape.box, solidSvg(shape, options), options.layer ?? 0, shape.hull);
    return shape;
  }

  /**
   * Many small parts of one material that do not overlap on screen (the legs on one side of
   * a package): one silhouette path and one top path for all, so the markup stays small.
   */
  cluster(
    plans: readonly (readonly Vec2[])[],
    z: number,
    h: number,
    material: Material,
    layer = 0,
  ) {
    if (!plans.length) return;
    const shapes = plans.map((plan) => prism(this.cam, plan, z, h, { sides: "body" }));
    const body = shapes
      .map((shape) => shape.faces.find((face) => face.tone === 1)?.d ?? "")
      .join("");
    const top = shapes
      .map((shape) => shape.faces.find((face) => face.tone === "top")?.d ?? "")
      .join("");
    const box: Box = {
      x0: Math.min(...shapes.map((shape) => shape.box.x0)),
      x1: Math.max(...shapes.map((shape) => shape.box.x1)),
      y0: Math.min(...shapes.map((shape) => shape.box.y0)),
      y1: Math.max(...shapes.map((shape) => shape.box.y1)),
      z0: z,
      z1: z + h,
    };
    this.push(
      box,
      `<g class="m-${material}"><path class="s1" d="${body}"/><path class="tp" d="${top}"/></g>`,
      layer,
      shapes.flatMap((shape) => shape.hull),
    );
  }

  /** Any markup with a world box (lines on a surface, a moving group). */
  push(box: Box, svg: string, layer = 0, hull?: readonly Vec2[]) {
    const corners =
      hull ??
      [box.x0, box.x1].flatMap((x) =>
        [box.y0, box.y1].flatMap((y) =>
          [box.z0, box.z1].map((z) => project(this.cam, [x, y, z]) as Vec2),
        ),
      );
    const { x0, y0, x1, y1 } = bounds(corners);
    this.items.push({ box, svg, rect: { x0, y0, x1, y1 }, layer, index: this.items.length });
  }

  /**
   * A part made of several solids: they are ordered among themselves and painted as one
   * group, so the live code can move or heat the whole part (`data-k`).
   */
  part(group: Attrs, build: (part: Scene) => void, layer = 0): Box {
    const inner = new Scene(this.cam);
    build(inner);
    const items = inner.items;
    if (!items.length) throw new Error("A figure part has no solids.");
    const box: Box = {
      x0: Math.min(...items.map((item) => item.box.x0)),
      x1: Math.max(...items.map((item) => item.box.x1)),
      y0: Math.min(...items.map((item) => item.box.y0)),
      y1: Math.max(...items.map((item) => item.box.y1)),
      z0: Math.min(...items.map((item) => item.box.z0)),
      z1: Math.max(...items.map((item) => item.box.z1)),
    };
    const rect = {
      x0: Math.min(...items.map((item) => item.rect.x0)),
      y0: Math.min(...items.map((item) => item.rect.y0)),
      x1: Math.max(...items.map((item) => item.rect.x1)),
      y1: Math.max(...items.map((item) => item.rect.y1)),
    };
    this.items.push({
      box,
      svg: `<g${attrs(group)}>${inner.render()}</g>`,
      rect,
      layer,
      index: this.items.length,
    });
    return box;
  }

  /** Markup of every item in paint order. */
  render(): string {
    return order(this.cam, this.items)
      .map((item) => item.svg)
      .join("");
  }
}

const EPS = 1e-6;

/**
 * -1 when `a` paints before `b`, 1 when after, 0 when their order does not matter.
 * Boxes that do not intersect have a separating axis; the viewer's side of that axis decides.
 */
export function compare(cam: Camera, a: Item, b: Item): number {
  if (a.layer !== b.layer) return a.layer < b.layer ? -1 : 1;
  const r = a.rect;
  const s = b.rect;
  if (r.x1 <= s.x0 + 0.05 || s.x1 <= r.x0 + 0.05 || r.y1 <= s.y0 + 0.05 || s.y1 <= r.y0 + 0.05)
    return 0;
  const p = a.box;
  const q = b.box;
  const ax = Math.cos((cam.azimuth * Math.PI) / 180);
  const ay = Math.sin((cam.azimuth * Math.PI) / 180);
  // Vertical first: a part that stands on another paints after it.
  if (p.z1 <= q.z0 + EPS) return -1;
  if (q.z1 <= p.z0 + EPS) return 1;
  if (p.x1 <= q.x0 + EPS && Math.abs(ax) > EPS) return ax > 0 ? -1 : 1;
  if (q.x1 <= p.x0 + EPS && Math.abs(ax) > EPS) return ax > 0 ? 1 : -1;
  if (p.y1 <= q.y0 + EPS && Math.abs(ay) > EPS) return ay > 0 ? -1 : 1;
  if (q.y1 <= p.y0 + EPS && Math.abs(ay) > EPS) return ay > 0 ? 1 : -1;
  const da = depth(cam, center(p));
  const db = depth(cam, center(q));
  return da === db ? 0 : da < db ? -1 : 1;
}

const center = (box: Box) =>
  [(box.x0 + box.x1) / 2, (box.y0 + box.y1) / 2, (box.z0 + box.z1) / 2] as const;

/**
 * Topological paint order over the overlapping pairs. Ties keep the insertion order. A cycle
 * (rare: three long parts that cross each other) is broken by the farthest center.
 */
export function order(cam: Camera, items: readonly Item[]): Item[] {
  const n = items.length;
  const after: number[][] = Array.from({ length: n }, () => []);
  const before = new Array<number>(n).fill(0);
  for (let i = 0; i < n; i++)
    for (let j = i + 1; j < n; j++) {
      const c = compare(cam, items[i] as Item, items[j] as Item);
      if (c < 0) {
        (after[i] as number[]).push(j);
        before[j] = (before[j] ?? 0) + 1;
      } else if (c > 0) {
        (after[j] as number[]).push(i);
        before[i] = (before[i] ?? 0) + 1;
      }
    }
  const done = new Array<boolean>(n).fill(false);
  const result: Item[] = [];
  const depthOf = items.map((item) => depth(cam, center(item.box)));
  while (result.length < n) {
    let next = -1;
    for (let i = 0; i < n; i++)
      if (!done[i] && before[i] === 0) {
        next = i;
        break;
      }
    if (next < 0) {
      // A cycle: take the farthest remaining item on the lowest layer.
      let best = Number.POSITIVE_INFINITY;
      for (let i = 0; i < n; i++) {
        if (done[i]) continue;
        const item = items[i] as Item;
        const key = item.layer * 1e6 + (depthOf[i] ?? 0);
        if (key < best) {
          best = key;
          next = i;
        }
      }
    }
    done[next] = true;
    result.push(items[next] as Item);
    for (const j of after[next] as number[]) before[j] = (before[j] ?? 0) - 1;
  }
  return result;
}
