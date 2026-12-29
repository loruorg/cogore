import type { Point, PortSide, RoutingMode } from "../doc/schema";
import type { Rect } from "../model/scene";

export interface RouteRequest {
  id: string;
  from: Point;
  to: Point;
  fromSide: PortSide;
  toSide: PortSide;
  obstacles: Rect[];
  mode: RoutingMode;
  waypoints?: Point[];
  occupied?: Set<string>;
}
export interface RouteResult {
  id: string;
  points: Point[];
  complete: boolean;
  visited: number;
}
const GRID = 8;
const DELTAS = [
  [1, 0],
  [1, 1],
  [0, 1],
  [-1, 1],
  [-1, 0],
  [-1, -1],
  [0, -1],
  [1, -1],
] as const;
const HEADINGS: Record<PortSide, number> = { right: 0, bottom: 2, left: 4, top: 6 };
type SearchNode = {
  x: number;
  y: number;
  heading: number;
  g: number;
  f: number;
  parent: SearchNode | null;
};

class Heap {
  private items: SearchNode[] = [];
  get size() {
    return this.items.length;
  }
  push(item: SearchNode): void {
    this.items.push(item);
    let i = this.items.length - 1;
    while (i > 0) {
      const parent = (i - 1) >> 1,
        above = this.items[parent];
      if (!above || above.f <= item.f) break;
      this.items[i] = above;
      i = parent;
    }
    this.items[i] = item;
  }
  pop(): SearchNode | undefined {
    const first = this.items[0],
      last = this.items.pop();
    if (!this.items.length || !last) return first;
    let i = 0;
    while (i * 2 + 1 < this.items.length) {
      let child = i * 2 + 1;
      if ((this.items[child + 1]?.f ?? Infinity) < (this.items[child]?.f ?? Infinity)) child++;
      const below = this.items[child];
      if (!below || below.f >= last.f) break;
      this.items[i] = below;
      i = child;
    }
    this.items[i] = last;
    return first;
  }
}

function simplify(points: Point[]): Point[] {
  const result: Point[] = [];
  for (const point of points) {
    const a = result.at(-2),
      b = result.at(-1);
    if (b?.x === point.x && b.y === point.y) continue;
    if (
      a &&
      b &&
      (b.x - a.x) * (point.y - b.y) === (b.y - a.y) * (point.x - b.x) &&
      (b.x - a.x) * (point.x - b.x) + (b.y - a.y) * (point.y - b.y) >= 0
    )
      result.pop();
    result.push(point);
  }
  return result;
}

function search(
  from: Point,
  to: Point,
  startHeading: number,
  endHeading: number | null,
  request: RouteRequest,
): RouteResult {
  const start = { x: Math.round(from.x / GRID), y: Math.round(from.y / GRID) };
  const end = { x: Math.round(to.x / GRID), y: Math.round(to.y / GRID) };
  const margin = 24;
  const minX =
    Math.min(start.x, end.x, ...request.obstacles.map((o) => Math.floor((o.x - 16) / GRID))) -
    margin;
  const maxX =
    Math.max(start.x, end.x, ...request.obstacles.map((o) => Math.ceil((o.x + o.w + 16) / GRID))) +
    margin;
  const minY =
    Math.min(start.y, end.y, ...request.obstacles.map((o) => Math.floor((o.y - 16) / GRID))) -
    margin;
  const maxY =
    Math.max(start.y, end.y, ...request.obstacles.map((o) => Math.ceil((o.y + o.h + 16) / GRID))) +
    margin;
  const blockedCache = new Map<string, boolean>();
  const blocked = (x: number, y: number) => {
    const key = `${x}:${y}`,
      known = blockedCache.get(key);
    if (known !== undefined) return known;
    const result = request.obstacles.some(
      (o) =>
        x * GRID > o.x - 16 &&
        x * GRID < o.x + o.w + 16 &&
        y * GRID > o.y - 16 &&
        y * GRID < o.y + o.h + 16,
    );
    blockedCache.set(key, result);
    return result;
  };
  const distance = (x: number, y: number) => {
    const dx = Math.abs(end.x - x),
      dy = Math.abs(end.y - y);
    return request.mode === "orthogonal"
      ? dx + dy
      : Math.max(dx, dy) + (Math.SQRT2 - 1) * Math.min(dx, dy);
  };
  const queue = new Heap(),
    best = new Map<string, number>();
  queue.push({
    ...start,
    heading: startHeading,
    g: 0,
    f: distance(start.x, start.y),
    parent: null,
  });
  let visited = 0;
  while (queue.size && visited < 100_000) {
    const current = queue.pop();
    if (!current) break;
    const key = `${current.x}:${current.y}:${current.heading}`;
    if ((best.get(key) ?? Infinity) < current.g) continue;
    visited++;
    if (
      current.x === end.x &&
      current.y === end.y &&
      (endHeading === null || current.heading === endHeading)
    ) {
      const points: Point[] = [];
      let cursor: SearchNode | null = current;
      while (cursor) {
        points.push({ x: cursor.x * GRID, y: cursor.y * GRID });
        cursor = cursor.parent;
      }
      return { id: request.id, points: simplify(points.reverse()), complete: true, visited };
    }
    for (let heading = 0; heading < 8; heading += request.mode === "orthogonal" ? 2 : 1) {
      const turn = Math.min(
        Math.abs(heading - current.heading),
        8 - Math.abs(heading - current.heading),
      );
      if (turn > 2 || (!current.parent && heading !== startHeading)) continue;
      const delta = DELTAS[heading];
      if (!delta) continue;
      const [dx, dy] = delta,
        x = current.x + dx,
        y = current.y + dy;
      if (x < minX || x > maxX || y < minY || y > maxY || blocked(x, y)) continue;
      if (dx && dy && (blocked(current.x + dx, current.y) || blocked(current.x, current.y + dy)))
        continue;
      const crossing = request.occupied?.has(`${x}:${y}`) ? 4 : 0;
      const clearance =
        blocked(x - 1, y) || blocked(x + 1, y) || blocked(x, y - 1) || blocked(x, y + 1) ? 0.4 : 0;
      const g =
        current.g +
        (dx && dy ? Math.SQRT2 : 1) +
        (turn === 2 ? 2 : turn * 0.3) +
        crossing +
        clearance;
      const nextKey = `${x}:${y}:${heading}`;
      if (g >= (best.get(nextKey) ?? Infinity)) continue;
      best.set(nextKey, g);
      queue.push({ x, y, heading, g, f: g + distance(x, y), parent: current });
    }
  }
  return { id: request.id, points: [from, to], complete: false, visited };
}

/** Shortest straight run at a pad, in world units. */
const MIN_STUB = 8;

/** Distance between two ports that face each other, or -1. */
function facingGap(request: RouteRequest) {
  const { from, to, fromSide, toSide } = request;
  if (fromSide === "right" && toSide === "left") return to.x - from.x;
  if (fromSide === "left" && toSide === "right") return from.x - to.x;
  if (fromSide === "bottom" && toSide === "top") return to.y - from.y;
  if (fromSide === "top" && toSide === "bottom") return from.y - to.y;
  return -1;
}

/** Pad, straight stub, one octilinear jog, straight stub, pad. Null if the jog does not fit. */
function jogRoute(a: Point, b: Point, stubA: Point, stubB: Point, side: PortSide): Point[] | null {
  const horizontal = side === "left" || side === "right";
  const along = horizontal ? Math.abs(stubB.x - stubA.x) : Math.abs(stubB.y - stubA.y);
  const across = horizontal ? Math.abs(stubB.y - stubA.y) : Math.abs(stubB.x - stubA.x);
  if (across > along + 0.5) {
    // Too steep for one 45 degree link: run straight across in the middle instead.
    const middle = horizontal ? (stubA.x + stubB.x) / 2 : (stubA.y + stubB.y) / 2;
    return horizontal
      ? [a, { x: middle, y: a.y }, { x: middle, y: b.y }, b]
      : [a, { x: a.x, y: middle }, { x: b.x, y: middle }, b];
  }
  const sign = (value: number) => (value < 0 ? -1 : 1);
  const rest = (along - across) / 2;
  if (horizontal) {
    const dx = sign(stubB.x - stubA.x),
      dy = sign(stubB.y - stubA.y);
    const p = { x: stubA.x + dx * rest, y: stubA.y };
    const q = { x: p.x + dx * across, y: p.y + dy * across };
    return [a, p, q, b];
  }
  const dx = sign(stubB.x - stubA.x),
    dy = sign(stubB.y - stubA.y);
  const p = { x: stubA.x, y: stubA.y + dy * rest };
  const q = { x: p.x + dx * across, y: p.y + dy * across };
  return [a, p, q, b];
}

/** A short preview is shown only while the worker computes an obstacle-safe route. */
export function previewRoute(from: Point, to: Point): Point[] {
  const x =
    from.x + Math.sign(to.x - from.x) * Math.min(Math.abs(to.x - from.x), Math.abs(to.y - from.y));
  return simplify([from, { x, y: to.y }, to]);
}

export function route(request: RouteRequest): RouteResult {
  if (request.mode === "direct")
    return {
      id: request.id,
      points: [request.from, ...(request.waypoints ?? []), request.to],
      complete: true,
      visited: 0,
    };
  const fromDelta = DELTAS[HEADINGS[request.fromSide]],
    toDelta = DELTAS[HEADINGS[request.toSide]];
  if (!fromDelta || !toDelta) throw new TypeError("Invalid port side.");
  // Facing ports with a short gap must not cross their stubs. Crossed stubs force a U loop.
  const gap = facingGap(request);
  if (!request.waypoints?.length && gap >= 0 && gap < 64) {
    const across =
      request.fromSide === "left" || request.fromSide === "right"
        ? request.to.y - request.from.y
        : request.to.x - request.from.x;
    if (Math.abs(across) < 0.5)
      return { id: request.id, points: [request.from, request.to], complete: true, visited: 0 };
  }
  const stub =
    gap >= 0 && gap < 64
      ? gap >= MIN_STUB * 2
        ? Math.max(MIN_STUB, Math.floor(gap / 2 / GRID) * GRID)
        : gap / 2
      : 24;
  const from = {
    x: request.from.x + fromDelta[0] * stub,
    y: request.from.y + fromDelta[1] * stub,
  };
  const to = { x: request.to.x + toDelta[0] * stub, y: request.to.y + toDelta[1] * stub };
  if (!request.waypoints?.length && gap >= 0 && gap < 64) {
    // A short jog between facing ports: straight runs at both pads, one 45 degree link.
    const jog = jogRoute(request.from, request.to, from, to, request.fromSide);
    if (jog) return { id: request.id, points: simplify(jog), complete: true, visited: 0 };
  }
  const stops = [from, ...(request.waypoints ?? []), to];
  let heading = HEADINGS[request.fromSide],
    visited = 0;
  const points = [request.from];
  for (let i = 1; i < stops.length; i++) {
    const a = stops[i - 1],
      b = stops[i];
    if (!a || !b) continue;
    const result = search(
      a,
      b,
      heading,
      i === stops.length - 1 ? (HEADINGS[request.toSide] + 4) % 8 : null,
      request,
    );
    visited += result.visited;
    if (!result.complete)
      return {
        id: request.id,
        points: previewRoute(request.from, request.to),
        complete: false,
        visited,
      };
    points.push(...result.points);
    const before = result.points.at(-2),
      last = result.points.at(-1);
    if (before && last)
      heading = DELTAS.findIndex(
        ([dx, dy]) => dx === Math.sign(last.x - before.x) && dy === Math.sign(last.y - before.y),
      );
  }
  points.push(request.to);
  return { id: request.id, points: simplify(points), complete: true, visited };
}

export function pointOnRoute(points: Point[], fraction: number): Point {
  const lengths = points
    .slice(1)
    .map((point, i) => Math.hypot(point.x - (points[i]?.x ?? 0), point.y - (points[i]?.y ?? 0)));
  let remaining = lengths.reduce((a, b) => a + b, 0) * Math.max(0, Math.min(1, fraction));
  for (let i = 0; i < lengths.length; i++) {
    const length = lengths[i] ?? 0,
      from = points[i],
      to = points[i + 1];
    if (from && to && remaining <= length && length > 0)
      return {
        x: from.x + ((to.x - from.x) * remaining) / length,
        y: from.y + ((to.y - from.y) * remaining) / length,
      };
    remaining -= length;
  }
  return points.at(-1) ?? { x: 0, y: 0 };
}
