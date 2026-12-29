import { type RouteRequest, route } from "./router";

type RouteMessage = { revision: number; routes: RouteRequest[] };
self.onmessage = (event: MessageEvent<RouteMessage>) => {
  const results = event.data.routes.map(route);
  const coordinates = new Float32Array(
    results.reduce((sum, result) => sum + result.points.length * 2, 0),
  );
  let cursor = 0;
  const routes = results.map((result) => {
    const offset = cursor;
    for (const point of result.points) {
      coordinates[cursor++] = point.x;
      coordinates[cursor++] = point.y;
    }
    return { id: result.id, offset, length: result.points.length, complete: result.complete };
  });
  self.postMessage(
    { revision: event.data.revision, routes, coordinates: coordinates.buffer },
    { transfer: [coordinates.buffer] },
  );
};
