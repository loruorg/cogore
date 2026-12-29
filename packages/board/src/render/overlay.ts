import type { Point } from "../doc/schema";
import {
  facingPad,
  HANDLE_RADIUS,
  handlePoint,
  handleZoom,
  padPoint,
  tracePoints,
} from "../input/connect";
import type { BoardHover, BoardModel, LinkDrag, PadSide } from "../model/board";
import type { SceneNode } from "../model/scene";
import { previewRoute } from "../route/router";
import { boardColor } from "./color";
import { type BoardColors, boxCorners, PART_RADIUS, type Primitive } from "./scene";

/** Interaction marks drawn above the board: hover, handles, link drags, targets and hints. */
export interface OverlayState {
  hover: BoardHover | null;
  /** Show connect handles on both sides of `selected`. */
  handles: boolean;
  /** The one selected part, if exactly one part is selected. */
  selected: string | null;
  /** The link being drawn or fading out. `end` is the drawn end in world units. */
  link?: { drag: LinkDrag; end: Point; snapped: boolean; alpha: number } | undefined;
  /** Targets of the selected part while the connect tool is on, before a drag. */
  tool?: { source: string; targets: ReadonlyMap<string, unknown> } | undefined;
  /** A part that refused a dropped link. */
  reject?: { id: string; alpha: number } | undefined;
  /** A calm attention cue. `start` is in scene ms. */
  hint?: { linkId?: string | undefined; nodeId?: string | undefined; start: number } | undefined;
  /** Traces that can take the part of a tray drag. */
  splice?: readonly string[] | undefined;
  /** Parts move under a drag: hover and handles stay hidden. */
  moving: boolean;
}

/** A hint glow breathes once per 1.6 s. */
export const HINT_CYCLE_MS = 1600;
const tints = new Map<string, string>();
/** A token color at a quantized alpha. Unknown color syntax returns undefined. */
export function tint(css: string, alpha: number): string | undefined {
  const step = Math.round(Math.max(0, Math.min(1, alpha)) * 20) / 20;
  if (step >= 1) return css;
  const key = `${css}|${step}`;
  let found = tints.get(key);
  if (found === undefined) {
    try {
      const [r = 0, g = 0, b = 0, a = 1] = boardColor(css);
      found = `rgb(${Math.round(r * 255)} ${Math.round(g * 255)} ${Math.round(b * 255)} / ${+(a * step).toFixed(3)})`;
    } catch {
      found = "";
    }
    if (tints.size > 512) tints.clear();
    tints.set(key, found);
  }
  return found || undefined;
}

/** A round dot or ring: a square box with a full radius. */
function disc(center: Point, radius: number) {
  return {
    points: boxCorners(center.x - radius, center.y - radius, radius * 2, radius * 2),
    radius,
  };
}

/** A rounded box around a part, `gap` world units outside its edge. */
const around = (node: SceneNode, gap: number) => ({
  points: boxCorners(node.x - gap, node.y - gap, node.w + gap * 2, node.h + gap * 2),
  radius: PART_RADIUS + gap,
});

/** Cut `trim` world units from both ends of a polyline. Short lines stay whole. */
export function trimPolyline(points: readonly Point[], trim: number): Point[] {
  let total = 0;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1],
      b = points[i];
    if (a && b) total += Math.hypot(b.x - a.x, b.y - a.y);
  }
  if (total <= trim * 2 + 8) return points.slice();
  const result: Point[] = [];
  let walked = 0;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1],
      b = points[i];
    if (!a || !b) continue;
    const length = Math.hypot(b.x - a.x, b.y - a.y);
    const from = Math.max(trim, walked),
      to = Math.min(total - trim, walked + length);
    if (to > from && length > 0) {
      const at = (d: number) => ({
        x: a.x + ((b.x - a.x) * (d - walked)) / length,
        y: a.y + ((b.y - a.y) * (d - walked)) / length,
      });
      if (!result.length) result.push(at(from));
      result.push(at(to));
    }
    walked += length;
  }
  return result;
}

/**
 * A closed lane around a polyline at `offset`, with chamfered end caps. Mitered joins keep
 * 45 and 90 degree corners parallel to the trace.
 */
export function laneLoop(points: readonly Point[], offset: number): Point[] {
  const count = points.length;
  if (count < 2) return [];
  const normals: Point[] = [];
  for (let i = 1; i < count; i++) {
    const a = points[i - 1] as Point,
      b = points[i] as Point;
    const length = Math.hypot(b.x - a.x, b.y - a.y) || 1;
    normals.push({ x: -(b.y - a.y) / length, y: (b.x - a.x) / length });
  }
  const side = (sign: number) =>
    points.map((point, i) => {
      const before = normals[Math.max(0, i - 1)] as Point,
        after = normals[Math.min(normals.length - 1, i)] as Point;
      let nx = before.x + after.x,
        ny = before.y + after.y;
      const length = Math.hypot(nx, ny) || 1;
      nx /= length;
      ny /= length;
      // Miter length so both offset lines stay parallel to their segments.
      const miter = offset / Math.max(0.5, nx * after.x + ny * after.y);
      return { x: point.x + nx * miter * sign, y: point.y + ny * miter * sign };
    });
  const left = side(1),
    right = side(-1);
  const cap = (point: Point, normal: Point, forward: number) => {
    const tx = normal.y * forward,
      ty = -normal.x * forward;
    const k = offset * (Math.SQRT2 - 1);
    return [
      { x: point.x + normal.x * k + tx * offset, y: point.y + normal.y * k + ty * offset },
      { x: point.x - normal.x * k + tx * offset, y: point.y - normal.y * k + ty * offset },
    ];
  };
  const first = points[0] as Point,
    last = points[count - 1] as Point;
  const loop = [
    ...left,
    ...cap(last, normals[normals.length - 1] as Point, 1),
    ...right.reverse(),
    ...cap(first, normals[0] as Point, -1).reverse(),
  ];
  loop.push({ ...(loop[0] as Point) });
  return loop;
}

/** Append interaction marks. `zoom` is the quantized label zoom of this scene. */
export function overlayPrimitives(
  out: Primitive[],
  model: BoardModel,
  state: OverlayState,
  colors: BoardColors,
  zoom: number,
): void {
  const nodes = model.scene.nodes;
  const px = 1 / handleZoom(zoom);
  const path = (
    points: Point[],
    color: string | undefined,
    width: number,
    extra: Partial<Extract<Primitive, { kind: "path" }>> = {},
  ) => {
    if (!color || points.length < 2) return;
    out.push({ kind: "path", points, color, width, ...extra });
  };
  const outline = (
    shape: { points: Point[]; radius: number },
    color: string | undefined,
    width: number,
    extra: Partial<Extract<Primitive, { kind: "path" }>> = {},
  ) => path(shape.points, color, width, { closed: true, radius: shape.radius, ...extra });
  const fillShape = (shape: { points: Point[]; radius: number }, color: string | undefined) => {
    if (color) path(shape.points, color, 0, { closed: true, radius: shape.radius, fill: color });
  };
  const link = state.link,
    source = link?.drag.source ?? state.tool?.source;
  const targets = link?.drag.targets ?? state.tool?.targets;
  const alpha = link?.alpha ?? 1;

  // Traces that can take the dragged part.
  for (const id of state.splice ?? []) path(tracePoints(model, id).slice(), colors.copperHot, 3);

  // Hint: a soft glow that breathes on a trace or around a part until the player acts.
  const hint = state.hint;
  if (hint) {
    const breathe = { motion: { kind: "breathe" as const, start: hint.start } };
    if (hint.linkId && model.scene.links.has(hint.linkId)) {
      const trace = trimPolyline(tracePoints(model, hint.linkId), 4);
      path(trace, colors.copperHot, 10 * px, breathe);
      path(trace, colors.copperHot, 2 * px, breathe);
    }
    const node = hint.nodeId ? nodes.get(hint.nodeId) : undefined;
    if (node) outline(around(node, 6 + 3 * px), colors.copperHot, 2 * px, breathe);
  }

  const hover = state.moving || link ? null : state.hover;
  if (hover?.kind === "trace" && model.scene.links.has(hover.id))
    path(tracePoints(model, hover.id).slice(), colors.copperHot, 3);

  // Targets of a link: a pad outline on each part that can take it. Others dim a little.
  if (source && targets) {
    // A light mask needs less: dark packages turn gray fast under a pale veil.
    const dim = tint(colors.mask, (lightMask(colors.mask) ? 0.25 : 0.5) * alpha),
      ring = tint(colors.pad, alpha);
    for (const node of nodes.values()) {
      if (node.kind !== "part" || node.id === source) continue;
      if (targets.has(node.id)) outline(around(node, 6), ring, 1.5);
      else fillShape(around(node, 1), dim);
    }
  }

  // Hover: a light outline on the part under a mouse or pen.
  const hovered =
    hover && hover.kind !== "trace" && hover.id !== state.selected
      ? nodes.get(hover.id)
      : undefined;
  if (hovered?.kind === "part" || hovered?.kind === "note")
    outline(around(hovered, 5), colors.silkMuted, 1.5);

  // Connect handles: a pad with a plus, on a short stub from the package edge.
  const handle = (node: SceneNode, side: PadSide, hot: boolean, opacity = 1) => {
    const center = handlePoint(node, side, zoom, model.scene);
    const edge = { x: padPoint(node, side).x, y: center.y };
    const radius = HANDLE_RADIUS * px;
    const fill = tint(hot ? colors.copperHot : colors.pad, opacity);
    path(
      [edge, { x: center.x + (side === "left" ? radius : -radius), y: center.y }],
      fill,
      1.5 * px,
    );
    fillShape(disc(center, radius), fill);
    const arm = 3.5 * px,
      ink = tint(colors.chip, opacity);
    path(
      [
        { x: center.x - arm, y: center.y },
        { x: center.x + arm, y: center.y },
      ],
      ink,
      1.6 * px,
    );
    path(
      [
        { x: center.x, y: center.y - arm },
        { x: center.x, y: center.y + arm },
      ],
      ink,
      1.6 * px,
    );
  };
  if (!link && !state.moving) {
    const selected = state.handles && state.selected ? nodes.get(state.selected) : undefined;
    const hotSide = hover?.kind === "port" ? hover : undefined;
    if (selected?.kind === "part")
      for (const side of ["left", "right"] as const)
        handle(selected, side, hotSide?.id === selected.id && hotSide.side === side);
    if (hotSide && hotSide.id !== selected?.id) {
      const node = nodes.get(hotSide.id);
      if (node?.kind === "part") handle(node, hotSide.side, true);
    }
  }

  // A refused drop: the target outline shows in the fail tone, then fades.
  const refused = state.reject ? nodes.get(state.reject.id) : undefined;
  if (refused && state.reject)
    outline(around(refused, 6), tint(colors.fail, state.reject.alpha), 2.5);

  if (!link) return;
  const from = nodes.get(link.drag.source);
  if (!from) return;
  // The part under the pointer: a strong pad outline when it can take the link, else fail.
  const over = link.drag.target ? nodes.get(link.drag.target) : undefined;
  if (over && !link.drag.end) {
    if (targets?.has(over.id)) outline(around(over, 6), tint(colors.pad, alpha), 3);
    else outline(around(over, 6), tint(colors.fail, alpha), 2);
  }
  // The live trace leaves the pad straight, then bends at 45 degrees toward its end. When the
  // end is clearly behind the package, it leaves from the other side, as the real trace will.
  const side = previewSide(from, link.drag.side, link.end);
  // The grabbed handle becomes a via where the trace bends: a pad ring with a drilled hole.
  const via = handlePoint(from, side, zoom, model.scene);
  const start = { x: padPoint(from, side).x, y: via.y };
  const stub = { x: start.x + (side === "left" ? -16 : 16) * px, y: start.y };
  const route = [start, ...previewRoute(stub, link.end)];
  const copper = tint(colors.copperHot, alpha);
  path(route, copper, 2, { reserve: 4 });
  fillShape(disc(via, 5.5 * px), copper);
  fillShape(disc(via, 2 * px), tint(colors.mask, alpha));
  // The free end is an open pad ring. On a target it fills, like a soldered joint.
  // Over a part that refuses the link, it becomes a ring with a slash: no.
  const refusing =
    (link.drag.target && !targets?.has(link.drag.target) && !link.drag.end) ||
    link.drag.end === "reject";
  if (refusing) {
    const no = tint(colors.fail, alpha),
      r = 7 * px,
      d = r * 0.62;
    outline(disc(link.end, r), no, 2 * px);
    path(
      [
        { x: link.end.x + d, y: link.end.y - d },
        { x: link.end.x - d, y: link.end.y + d },
      ],
      no,
      2 * px,
    );
    return;
  }
  const end = disc(link.end, 6 * px);
  if (link.snapped) fillShape(end, copper);
  else outline(end, copper, 1.5 * px);
}

const lightness = new Map<string, boolean>();
function lightMask(css: string): boolean {
  let found = lightness.get(css);
  if (found === undefined) {
    try {
      const [r = 0, g = 0, b = 0] = boardColor(css);
      found = 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.5;
    } catch {
      found = false;
    }
    lightness.set(css, found);
  }
  return found;
}

/** The side a preview trace leaves from: the grabbed side, until the end passes the package. */
export function previewSide(node: SceneNode, grabbed: PadSide, end: Point): PadSide {
  if (grabbed === "right" && end.x < node.x) return "left";
  if (grabbed === "left" && end.x > node.x + node.w) return "right";
  return grabbed;
}

/** The drawn end of a link: the pointer, or the facing pad of a target that can take it. */
export function linkGoal(model: BoardModel, drag: LinkDrag): { point: Point; snapped: boolean } {
  const target =
    drag.target && drag.targets.has(drag.target) ? model.scene.nodes.get(drag.target) : undefined;
  const source = model.scene.nodes.get(drag.source);
  if (!target || !source) return { point: drag.point, snapped: false };
  return { point: padPoint(target, facingPad(target, source)), snapped: true };
}

const easeOut = (t: number) => 1 - (1 - t) ** 3;
/** Snap ease, cancel fade, refusal hold and fade, in ms. */
export const SNAP_MS = 110;
export const CANCEL_MS = 160;
export const REFUSE_HOLD_MS = 180;
export const REFUSE_FADE_MS = 220;

/**
 * Time-based state of link drags for the renderer. Pointer input writes `model.linking`;
 * this eases the snap, fades a cancelled trace, and flashes a refusal once.
 */
export class LinkPaint {
  private drag: LinkDrag | undefined;
  private ending: { end: NonNullable<LinkDrag["end"]>; at: number } | undefined;
  private shown: Point | undefined;
  private easeFrom: Point | undefined;
  private easeAt = -1;
  private snapped = false;
  private refused: { id: string; at: number } | undefined;
  link: OverlayState["link"];
  reject: OverlayState["reject"];

  update(model: BoardModel, value: LinkDrag | null, now: number) {
    if (!value) return;
    if (value.end) {
      this.drag = value;
      this.ending = { end: value.end, at: now };
      if (value.end === "reject" && value.target) this.refused = { id: value.target, at: now };
      return;
    }
    const goal = linkGoal(model, value);
    if (!this.drag || this.ending) {
      this.ending = undefined;
      this.shown = undefined;
      this.easeAt = -1;
    } else if (
      goal.snapped !== this.snapped ||
      (goal.snapped && value.target !== this.drag.target)
    ) {
      this.easeFrom = this.shown;
      this.easeAt = now;
    }
    this.snapped = goal.snapped;
    this.drag = value;
  }

  /** Compute this frame. Returns true while the next frame still changes. */
  advance(model: BoardModel, now: number, reduced: boolean): boolean {
    let moving = false;
    const drag = this.drag;
    if (drag) {
      let alpha = 1;
      if (this.ending) {
        const duration =
          reduced || this.ending.end === "connect"
            ? 0
            : this.ending.end === "reject"
              ? REFUSE_FADE_MS
              : CANCEL_MS;
        alpha = duration ? 1 - (now - this.ending.at) / duration : 0;
      }
      if (alpha <= 0) {
        this.drag = this.ending = this.shown = undefined;
        this.link = undefined;
      } else {
        const goal = linkGoal(model, drag);
        let end = goal.point;
        if (!this.ending && this.easeAt >= 0 && this.easeFrom && !reduced) {
          const t = Math.min(1, (now - this.easeAt) / SNAP_MS);
          const k = easeOut(t);
          end = {
            x: this.easeFrom.x + (goal.point.x - this.easeFrom.x) * k,
            y: this.easeFrom.y + (goal.point.y - this.easeFrom.y) * k,
          };
          if (t < 1) moving = true;
          else this.easeAt = -1;
        } else if (this.ending && this.shown) end = this.shown;
        this.shown = end;
        this.link = { drag, end, snapped: goal.snapped && !this.ending, alpha };
        if (this.ending) moving = true;
      }
    } else this.link = undefined;
    if (this.refused) {
      const t = now - this.refused.at;
      const total = REFUSE_HOLD_MS + REFUSE_FADE_MS;
      if (t >= total) {
        this.refused = undefined;
        this.reject = undefined;
      } else {
        const alpha = reduced || t < REFUSE_HOLD_MS ? 1 : 1 - (t - REFUSE_HOLD_MS) / REFUSE_FADE_MS;
        this.reject = { id: this.refused.id, alpha };
        moving = true;
      }
    } else this.reject = undefined;
    return moving;
  }
}
