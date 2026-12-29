import type { Point } from "../doc/schema";
import type { SceneIndex } from "../model/scene";
import { linkPorts } from "../route/ports";
import { previewRoute } from "../route/router";

export interface DragPreview {
  ids: ReadonlySet<string>;
  dx: number;
  dy: number;
}

const moves = new WeakMap<
  SceneIndex,
  { revision: number; ids: ReadonlySet<string>; nodes: ReadonlySet<string> }
>();
const stationary: ReadonlySet<string> = new Set();

/** Match BoardModel.move, including zone children and fixed parts, without editing the doc. */
export function previewNodes(scene: SceneIndex, preview?: DragPreview): ReadonlySet<string> {
  if (!preview || (!preview.dx && !preview.dy)) return stationary;
  const revision = scene.revision.peek();
  let cache = moves.get(scene);
  if (!cache || cache.revision !== revision || cache.ids !== preview.ids) {
    const nodes = new Set(preview.ids);
    for (const id of preview.ids)
      if (scene.nodes.get(id)?.kind === "zone")
        for (const child of scene.descendants(id)) nodes.add(child);
    for (const id of nodes) {
      const node = scene.nodes.get(id);
      if (!node || node.locked) nodes.delete(id);
    }
    cache = { revision, ids: preview.ids, nodes };
    moves.set(scene, cache);
  }
  return cache.nodes;
}

/** Pass moving only within the current synchronous render pass. */
export function displayPorts(
  scene: SceneIndex,
  id: string,
  preview?: DragPreview,
  moving = previewNodes(scene, preview),
) {
  const ports = linkPorts(scene, id),
    link = scene.links.get(id);
  if (!ports || !link || !preview) return ports;
  const from = moving.has(link.from.node);
  const to = moving.has(link.to.node);
  if (!from && !to) return ports;
  return {
    ...ports,
    from: from ? { x: ports.from.x + preview.dx, y: ports.from.y + preview.dy } : ports.from,
    to: to ? { x: ports.to.x + preview.dx, y: ports.to.y + preview.dy } : ports.to,
  };
}

interface RouteCache {
  source: Point[] | undefined;
  ax: number;
  ay: number;
  bx: number;
  by: number;
  points: Point[];
}
const caches = new WeakMap<SceneIndex, { revision: number; routes: Map<string, RouteCache> }>();

/** Scene strokes and both traffic renderers read the same temporary path. */
export function displayRoute(
  scene: SceneIndex,
  id: string,
  preview?: DragPreview,
  moving = previewNodes(scene, preview),
): Point[] {
  const link = scene.links.get(id);
  if (!link) return [];
  const source = scene.routes.get(id);
  const from = moving.has(link.from.node);
  const to = moving.has(link.to.node);
  if (!from && !to && source) return source;
  const ports = displayPorts(scene, id, preview, moving);
  if (!ports) return [];
  const revision = scene.revision.peek();
  let cache = caches.get(scene);
  if (!cache || cache.revision !== revision) {
    cache = { revision, routes: new Map() };
    caches.set(scene, cache);
  }
  const previous = cache.routes.get(id);
  if (
    previous &&
    previous.source === source &&
    previous.ax === ports.from.x &&
    previous.ay === ports.from.y &&
    previous.bx === ports.to.x &&
    previous.by === ports.to.y
  )
    return previous.points;
  let points: Point[];
  if (from && to && source && preview && !link.waypoints?.length) {
    points = source.map((point) => ({ x: point.x + preview.dx, y: point.y + preview.dy }));
  } else if (link.waypoints?.length) {
    points = [ports.from];
    for (const next of [...link.waypoints, ports.to]) {
      const last = points.at(-1);
      if (last) points.push(...previewRoute(last, next).slice(1));
    }
  } else points = previewRoute(ports.from, ports.to);
  cache.routes.set(id, {
    source,
    ax: ports.from.x,
    ay: ports.from.y,
    bx: ports.to.x,
    by: ports.to.y,
    points,
  });
  return points;
}
