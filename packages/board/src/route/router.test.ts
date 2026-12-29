import { expect, it } from "vitest";
import { pointOnRoute, type RouteRequest, route } from "./router";

const request: RouteRequest = {
  id: "a",
  from: { x: 0, y: 0 },
  to: { x: 400, y: 160 },
  fromSide: "right",
  toSide: "left",
  mode: "trace",
  obstacles: [{ x: 144, y: -48, w: 96, h: 160 }],
};
it("routes around obstacles with only 0, 45 and 90 degree segments", () => {
  const result = route(request);
  expect(result.complete).toBe(true);
  expect(result.points[0]).toEqual(request.from);
  expect(result.points.at(-1)).toEqual(request.to);
  for (let i = 1; i < result.points.length; i++) {
    const a = result.points[i - 1],
      b = result.points[i];
    if (!a || !b) continue;
    const dx = b.x - a.x,
      dy = b.y - a.y;
    expect(dx === 0 || dy === 0 || Math.abs(dx) === Math.abs(dy)).toBe(true);
    for (let t = 0; t <= 1; t += 0.01) {
      const x = a.x + dx * t,
        y = a.y + dy * t;
      expect(x > 128 && x < 256 && y > -64 && y < 128).toBe(false);
    }
  }
  expect(route(request)).toEqual(result);
});
it("supports orthogonal and direct modes", () => {
  const result = route({ ...request, mode: "orthogonal" });
  expect(result.complete).toBe(true);
  for (let i = 1; i < result.points.length; i++) {
    const a = result.points[i - 1],
      b = result.points[i];
    expect(a?.x === b?.x || a?.y === b?.y).toBe(true);
  }
  expect(route({ ...request, mode: "direct" }).points).toEqual([request.from, request.to]);
});
it("reports blocked routes and interpolates distance, not point count", () => {
  const result = route({ ...request, obstacles: [{ x: -32, y: -32, w: 96, h: 96 }] });
  expect(result.complete).toBe(false);
  expect(
    pointOnRoute(
      [
        { x: 0, y: 0 },
        { x: 100, y: 0 },
        { x: 100, y: 300 },
      ],
      0.5,
    ),
  ).toEqual({ x: 100, y: 100 });
});
it("routes close facing ports pad to pad without a U loop", () => {
  const close: RouteRequest = {
    id: "close",
    from: { x: 144, y: 40 },
    to: { x: 176, y: 40 },
    fromSide: "right",
    toSide: "left",
    mode: "trace",
    obstacles: [],
  };
  expect(route(close).points).toEqual([close.from, close.to]);
  const offset = route({ ...close, to: { x: 176, y: 56 } }).points;
  expect(offset[0]).toEqual(close.from);
  expect(offset.at(-1)).toEqual({ x: 176, y: 56 });
  // Every run moves toward the target pad: no point goes back past either pad.
  for (const point of offset) expect(point.x >= 144 && point.x <= 176).toBe(true);
  for (let i = 1; i < offset.length; i++) {
    const a = offset[i - 1],
      b = offset[i];
    if (!a || !b) continue;
    const dx = b.x - a.x,
      dy = b.y - a.y;
    expect(dx === 0 || dy === 0 || Math.abs(dx) === Math.abs(dy)).toBe(true);
  }
  // The first and last runs are straight and at least the minimum stub long.
  const first = offset[1],
    beforeLast = offset.at(-2);
  expect(first && first.y === 40 && first.x - 144 >= 8).toBe(true);
  expect(beforeLast && beforeLast.y === 56 && 176 - beforeLast.x >= 8).toBe(true);
});
