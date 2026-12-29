import { expect, it } from "vitest";
import parts from "../../../content/text/en/parts.json";
import { fitText, linkLabel, partLabels, partName, protocolName } from "./scene";

it("names every catalog part with a short plain name", () => {
  const ids = Object.keys(parts);
  expect(ids.length).toBeGreaterThan(100);
  const fallback = (id: string) =>
    id
      .split(/[.-]/)
      .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
      .join(" ");
  for (const id of ids) {
    const name = partName(id);
    expect(name, id).not.toBe(fallback(id));
    expect(name.length, id).toBeLessThanOrEqual(24);
    expect(name).not.toMatch(/\u2014/);
  }
  expect(partName("svc.ratelimit")).toBe("Rate limiter");
  expect(partName("net.lb.l7")).toBe("Load balancer (L7)");
  expect(partName("geo.city")).toBe("City");
  expect(new Set(ids.map(partName)).size).toBe(ids.length);
});

it("shows protocol display names and keeps unknown ids readable", () => {
  expect(
    ["http1", "http2", "grpc", "websocket", "longpoll", "jsonrpc", "resp"].map(protocolName),
  ).toEqual(["HTTP/1.1", "HTTP/2", "gRPC", "WebSocket", "Long poll", "JSON-RPC", "Redis"]);
  expect(protocolName("quic")).toBe("QUIC");
});

it("keeps board text at 11 CSS px or more and shortens long names inside the package", () => {
  for (const zoom of [0.3, 0.45, 0.7, 1, 2]) {
    for (const line of partLabels("API server", "1 replica", 144, 88, zoom))
      expect(line.size * zoom).toBeGreaterThanOrEqual(11 - 1e-9);
  }
  // Too little room for two lines at fit zoom: the detail line hides, the title stays.
  expect(partLabels("Postgres", "1 replica", 144, 88, 0.45).map((line) => line.text)).toEqual([
    "Postgres",
  ]);
  expect(partLabels("Redis cache", "1 replica", 144, 88, 0.45).map((line) => line.text)).toEqual([
    "Redis",
    "cache",
  ]);
  expect(partLabels("API server", "1 replica", 144, 88, 1)).toHaveLength(2);
  expect(fitText("A very long part name for this package", 14, 100)).toMatch(/…$/);
});

it("places a trace label off parts and zone edges, or hides it", () => {
  const points = [
    { x: 0, y: 0 },
    { x: 400, y: 0 },
  ];
  const free = linkLabel(points, "SQL", 1, []);
  expect(free?.size).toBe(11);
  // A part over the middle moves the label along the run.
  const moved = linkLabel(points, "SQL", 1, [{ x: 150, y: -40, w: 100, h: 80 }]);
  expect(moved).toBeDefined();
  expect((moved?.point.x ?? 0) + 20 < 150 || (moved?.point.x ?? 0) > 250).toBe(true);
  // A run shorter than the label hides it.
  expect(
    linkLabel(
      [
        { x: 0, y: 0 },
        { x: 20, y: 0 },
      ],
      "WebSocket",
      1,
      [],
    ),
  ).toBeUndefined();
});
