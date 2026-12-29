import type { Point } from "../doc/schema";
import type { BoardHover, BoardModel, LinkDrag, PadSide } from "../model/board";
import type { Rect, SceneIndex } from "../model/scene";
import { zoomStep } from "../render/scene";
import { linkPorts } from "../route/ports";
import { previewRoute } from "../route/router";

export type PointerKind = "mouse" | "pen" | "touch";
export const pointerKind = (type: string): PointerKind =>
  type === "touch" ? "touch" : type === "pen" ? "pen" : "mouse";

/** Screen distance from the package edge to the center of a connect handle, in CSS px. */
export const HANDLE_GAP = 16;
/** Drawn handle radius in CSS px. */
export const HANDLE_RADIUS = 7;
/** Pad column width inside each side edge, in CSS px. */
const COLUMN: Record<PointerKind, number> = { mouse: 16, pen: 16, touch: 22 };
/** The middle of a package stays free for a move drag, in CSS px. */
const MIN_BODY: Record<PointerKind, number> = { mouse: 24, pen: 24, touch: 40 };
/** A thin band just outside each side edge also starts a link, in CSS px. */
const OUTSIDE: Record<PointerKind, number> = { mouse: 10, pen: 12, touch: 0 };
/** Handle hit radius in CSS px. Touch gets a 48 px target. */
const HANDLE_HIT: Record<PointerKind, number> = { mouse: 12, pen: 14, touch: 24 };
/** Trace hit tolerance in CSS px. */
export const TRACE_HIT: Record<PointerKind, number> = { mouse: 6, pen: 12, touch: 20 };
/** Part hit tolerance while a link is drawn, in CSS px. A near miss still finds the part. */
const TARGET_HIT: Record<PointerKind, number> = { mouse: 10, pen: 12, touch: 20 };
const SIDES: readonly PadSide[] = ["left", "right"];

type Box = Pick<Rect, "x" | "y" | "w" | "h">;

/**
 * Handles and pad columns use the quantized label zoom, so the drawn handle and its hit area
 * stay in the same place between zoom steps.
 */
export const handleZoom = (zoom: number) => zoomStep(zoom);

/**
 * Center of a connect handle in world units. With a scene, the handle moves off the end of any
 * trace on that side, so it never covers a link that is already there.
 */
export function handlePoint(
  node: Box & { id?: string },
  side: PadSide,
  zoom: number,
  scene?: SceneIndex,
): Point {
  const gap = HANDLE_GAP / handleZoom(zoom);
  const x = side === "left" ? node.x - gap : node.x + node.w + gap;
  const middle = node.y + node.h / 2;
  if (!scene || node.id === undefined) return { x, y: middle };
  const taken: number[] = [];
  for (const id of scene.adjacency.get(node.id) ?? []) {
    const link = scene.links.get(id),
      ports = linkPorts(scene, id);
    if (!link || !ports) continue;
    if (link.from.node === node.id && ports.fromSide === side) taken.push(ports.from.y);
    if (link.to.node === node.id && ports.toSide === side) taken.push(ports.to.y);
  }
  const room = (y: number) => Math.min(...taken.map((at) => Math.abs(at - y)));
  // Keep a 5 px gap between the handle edge and any trace end.
  if (!taken.length || room(middle) >= (HANDLE_RADIUS + 5) / handleZoom(zoom))
    return { x, y: middle };
  let best = middle;
  for (const y of [node.y + node.h * 0.25, node.y + node.h * 0.75])
    if (room(y) > room(best)) best = y;
  return { x, y: best };
}

/** Width of the pad column that starts a link, in world units. Small packages keep a body. */
export function padColumn(node: Box, zoom: number, kind: PointerKind): number {
  const screen = node.w * zoom;
  return Math.max(0, Math.min(COLUMN[kind], (screen - MIN_BODY[kind]) / 2)) / zoom;
}

/**
 * True when a connect handle is drawn: on both sides of the one selected part, and on the
 * pad column under a mouse or pen.
 */
export function handleShown(model: BoardModel, id: string, side: PadSide): boolean {
  if (!model.linkHandles.peek() || !model.canEditLinks) return false;
  if (model.scene.nodes.get(id)?.kind !== "part") return false;
  const selection = model.selection.peek();
  if (selection.size === 1 && selection.has(id)) return true;
  const hover = model.hover.peek();
  return hover?.kind === "port" && hover.id === id && hover.side === side;
}

/** Where a link leaves a package side, in world units. */
export function padPoint(node: Box, side: PadSide): Point {
  return { x: side === "left" ? node.x : node.x + node.w, y: node.y + node.h / 2 };
}

/** The pad side of `node` that faces `other`. */
export function facingPad(node: Box, other: Box): PadSide {
  return other.x + other.w / 2 < node.x + node.w / 2 ? "left" : "right";
}

/** True when this part can be moved by a drag now. */
export function canMove(model: BoardModel, id: string): boolean {
  return !model.readOnly.peek() && model.editingEnabled.peek() && !model.isLocked(id);
}

/**
 * The pad column or connect handle under a point. `shown` tells which handles are drawn.
 * Only the top package under the point owns it.
 */
export function portAt(
  model: BoardModel,
  world: Point,
  kind: PointerKind,
  shown: (id: string, side: PadSide) => boolean = () => false,
): { id: string; side: PadSide } | null {
  const zoom = model.camera.peek().zoom;
  const reach = (HANDLE_GAP + HANDLE_HIT[kind]) / Math.min(zoom, handleZoom(zoom));
  const nearby = model.scene.query({
    x: world.x - reach,
    y: world.y - reach,
    w: reach * 2,
    h: reach * 2,
  });
  // Handles draw above the packages, so they win.
  for (let i = nearby.length - 1; i >= 0; i--) {
    const node = nearby[i];
    if (node?.kind !== "part") continue;
    for (const side of SIDES) {
      if (!shown(node.id, side)) continue;
      const center = handlePoint(node, side, zoom, model.scene);
      if (Math.hypot(world.x - center.x, world.y - center.y) <= HANDLE_HIT[kind] / zoom)
        return { id: node.id, side };
    }
  }
  const outside = OUTSIDE[kind] / zoom;
  for (let i = nearby.length - 1; i >= 0; i--) {
    const node = nearby[i];
    if (!node || node.kind === "zone") continue;
    if (world.y < node.y || world.y > node.y + node.h) continue;
    if (world.x < node.x - outside || world.x > node.x + node.w + outside) continue;
    // A note above the point hides the pads below it.
    if (node.kind !== "part") {
      if (world.x >= node.x && world.x <= node.x + node.w) return null;
      continue;
    }
    const column = padColumn(node, zoom, kind);
    if (world.x <= node.x + column && (column > 0 || world.x < node.x))
      return { id: node.id, side: "left" };
    if (world.x >= node.x + node.w - column && (column > 0 || world.x > node.x + node.w))
      return { id: node.id, side: "right" };
    if (world.x >= node.x && world.x <= node.x + node.w) return null;
  }
  return null;
}

/** Polyline of a link as drawn now. */
export function tracePoints(model: BoardModel, id: string): readonly Point[] {
  const stored = model.scene.routes.get(id);
  if (stored) return stored;
  const ports = linkPorts(model.scene, id);
  return ports ? previewRoute(ports.from, ports.to) : [];
}

/** Distance from a point to a polyline. */
export function polylineDistance(points: readonly Point[], world: Point): number {
  let best = Infinity;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1],
      b = points[i];
    if (!a || !b) continue;
    const dx = b.x - a.x,
      dy = b.y - a.y,
      length = dx * dx + dy * dy;
    const t = length
      ? Math.max(0, Math.min(1, ((world.x - a.x) * dx + (world.y - a.y) * dy) / length))
      : 0;
    best = Math.min(best, Math.hypot(world.x - a.x - dx * t, world.y - a.y - dy * t));
  }
  return best;
}

/** The closest trace within the hit tolerance, or null. */
export function traceAt(model: BoardModel, world: Point, kind: PointerKind): string | null {
  const tolerance = TRACE_HIT[kind] / model.camera.peek().zoom;
  let found: string | null = null,
    best = tolerance;
  for (const id of model.scene.links.keys()) {
    const distance = polylineDistance(tracePoints(model, id), world);
    if (distance <= best) {
      best = distance;
      found = id;
    }
  }
  return found;
}

/** What a mouse or pen points at: a pad column, a part, a trace, or nothing. */
export function hoverAt(
  model: BoardModel,
  world: Point,
  kind: PointerKind,
  connect: boolean,
  shown?: (id: string, side: PadSide) => boolean,
): BoardHover | null {
  if (connect) {
    const port = portAt(model, world, kind, shown);
    if (port) return { kind: "port", ...port };
  }
  const hit = model.scene.hit(world, (kind === "touch" ? 20 : 6) / model.camera.peek().zoom);
  if (hit && hit.kind !== "zone") return { kind: "part", id: hit.id };
  const trace = traceAt(model, world, kind);
  if (trace) return { kind: "trace", id: trace };
  return hit ? { kind: "part", id: hit.id } : null;
}

export function sameHover(a: BoardHover | null, b: BoardHover | null): boolean {
  if (!a || !b) return a === b;
  if (a.kind === "port") return b.kind === "port" && a.id === b.id && a.side === b.side;
  return a.kind === b.kind && a.id === b.id;
}

/** Coarse call order: clients call the edge, the edge calls compute, compute calls stores. */
const TIER: Readonly<Record<string, number>> = {
  client: 0,
  dns: 1,
  cdn: 1,
  edge_fn: 1,
  security: 1,
  lb: 1,
  cache: 3,
  sql_db: 3,
  kv_db: 3,
  vector_db: 3,
  olap: 3,
  search: 3,
  object_store: 3,
  feature_store: 3,
  wallet: 3,
  llm_api: 3,
  observability: 3,
  stream_proc: 3,
};
const tier = (model: BoardModel, id: string) => {
  const type = model.scene.nodes.get(id)?.type ?? "";
  return TIER[model.catalog.get(type)?.behaviour ?? ""] ?? 2;
};

/**
 * Every part that can take a link from `source`, with the direction to use. When both directions
 * are valid, the caller tier decides (a drag from a database to its API still makes the API the
 * caller); on a tie the drag direction wins. When only one direction is valid, it is used.
 */
export function linkTargets(
  model: BoardModel,
  source: string,
): Map<string, { from: string; to: string }> {
  const result = new Map<string, { from: string; to: string }>();
  if (!model.canEditLinks || model.scene.nodes.get(source)?.kind !== "part") return result;
  // A second parallel link between the same two parts is almost never what a drag means.
  const linked = new Set<string>();
  for (const id of model.scene.adjacency.get(source) ?? []) {
    const link = model.scene.links.get(id);
    if (link) linked.add(`${link.from.node}>${link.to.node}`);
  }
  const open = (from: string, to: string) =>
    !linked.has(`${from}>${to}`) && model.canConnect(from, to);
  const own = tier(model, source);
  for (const node of model.scene.nodes.values()) {
    if (node.kind !== "part" || node.id === source) continue;
    const forward = open(source, node.id);
    const backward = (!forward || tier(model, node.id) < own) && open(node.id, source);
    if (backward) result.set(node.id, { from: node.id, to: source });
    else if (forward) result.set(node.id, { from: source, to: node.id });
  }
  return result;
}

export interface LinkGesture {
  readonly value: LinkDrag;
  move(world: Point): LinkDrag;
  /** Release at `world`. Calls `connect` only for a valid target. */
  drop(world: Point): NonNullable<LinkDrag["end"]>;
  cancel(): void;
}

/**
 * Drag to connect. The preview lives in `model.linking`; the document changes once, through
 * `connect`, and only on a release over a part that can take the link.
 */
export function linkGesture(
  model: BoardModel,
  source: string,
  side: PadSide,
  start: Point,
  connect: (from: string, to: string) => void,
  kind: PointerKind = "mouse",
): LinkGesture {
  let state: LinkDrag = {
    source,
    side,
    point: start,
    target: null,
    targets: linkTargets(model, source),
  };
  let open = true;
  model.linking.value = state;
  const finish = (end: NonNullable<LinkDrag["end"]>) => {
    open = false;
    // The last value carries the outcome, so a renderer can fade or flash it.
    model.linking.value = { ...state, end };
    model.linking.value = null;
  };
  const gesture: LinkGesture = {
    get value() {
      return state;
    },
    move(world) {
      if (!open) return state;
      const zoom = model.camera.peek().zoom;
      const hit = model.scene.hit(world, TARGET_HIT[kind] / zoom);
      const target = hit && hit.kind !== "zone" && hit.id !== source ? hit.id : null;
      if (state.target !== target || state.point.x !== world.x || state.point.y !== world.y) {
        state = { ...state, point: world, target };
        model.linking.value = state;
      }
      return state;
    },
    drop(world) {
      if (!open) return "cancel";
      gesture.move(world);
      const pair = state.target ? state.targets.get(state.target) : undefined;
      const end = pair ? "connect" : state.target ? "reject" : "cancel";
      finish(end);
      if (pair) connect(pair.from, pair.to);
      return end;
    },
    cancel() {
      if (open) finish("cancel");
    },
  };
  return gesture;
}
