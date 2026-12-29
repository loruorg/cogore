import type { Point } from "../doc/schema";

export interface PlacementTarget {
  type: string;
  point: Point;
  linkId: string | null;
}
export interface PlacementTrace {
  id: string;
  points: readonly Point[];
}

/** Pure geometry, also serialized into the early home input script. */
export function placementFromTraces(
  type: string,
  world: Point,
  zoom: number,
  traces: Iterable<PlacementTrace>,
  tolerancePx = 20,
  accepts: (id: string) => boolean = () => true,
): PlacementTarget {
  let closest = world;
  let linkId: string | null = null;
  let distance = tolerancePx / zoom;
  for (const { id, points } of traces) {
    for (let index = 1; index < points.length; index++) {
      const a = points[index - 1];
      const b = points[index];
      if (!a || !b) continue;
      const dx = b.x - a.x;
      const dy = b.y - a.y;
      const lengthSquared = dx * dx + dy * dy;
      if (!lengthSquared) continue;
      const t = Math.max(
        0,
        Math.min(1, ((world.x - a.x) * dx + (world.y - a.y) * dy) / lengthSquared),
      );
      const point = { x: a.x + dx * t, y: a.y + dy * t };
      const next = Math.hypot(world.x - point.x, world.y - point.y);
      if (next <= distance && accepts(id)) {
        closest = point;
        distance = next;
        linkId = id;
      }
    }
  }
  return {
    type,
    point: {
      x: Math.round((closest.x - 72) / 8) * 8,
      y: Math.round((closest.y - 44) / 8) * 8,
    },
    linkId,
  };
}
