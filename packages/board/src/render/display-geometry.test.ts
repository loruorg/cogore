import { expect, it } from "vitest";
import { createDocument, exportDocument, roots } from "../doc/document";
import { BoardModel, defaultLink } from "../model/board";
import { linkPorts } from "../route/ports";
import { displayRoute, previewNodes } from "./display-geometry";
import { scenePrimitives } from "./scene";
import { cssBoardColors } from "./svg";
import { TrafficTraces } from "./traffic";

function fixture() {
  return new BoardModel(
    createDocument({
      schema: 1,
      catalogVersion: "1",
      priceTable: "2026-10",
      parts: [
        { id: "a", type: "svc.api.fast", x: 0, y: 0, parent: "host", props: {}, locked: false },
        { id: "b", type: "svc.api.fast", x: 400, y: 0, parent: "host", props: {}, locked: false },
        {
          id: "fixed",
          type: "svc.api.fast",
          x: 800,
          y: 0,
          parent: "host",
          props: {},
          locked: true,
        },
      ],
      zones: [
        {
          id: "host",
          type: "zone.host",
          x: -32,
          y: -32,
          w: 1000,
          h: 200,
          parent: null,
          props: {},
          locked: false,
        },
      ],
      connections: [
        {
          id: "ab",
          ...defaultLink("a", "b", "out", "in", "http2"),
        },
        {
          id: "bf",
          ...defaultLink("b", "fixed", "out", "in", "http2"),
        },
      ],
    }),
    new Map(),
  );
}

it("part preview moves trace and traffic endpoints without changing the saved board or other traces", () => {
  const model = fixture(),
    before = exportDocument(model.doc);
  const ports = linkPorts(model.scene, "ab");
  if (!ports) throw new Error("Fixture ports are missing.");
  const route = [ports.from, { x: 240, y: -80 }, ports.to];
  model.scene.routes.set("ab", route);
  const other = displayRoute(model.scene, "bf");
  const preview = { ids: new Set(["a"]), dx: 24, dy: 56 };
  const points = displayRoute(model.scene, "ab", preview);
  expect(points[0]).toEqual({ x: ports.from.x + 24, y: ports.from.y + 56 });
  expect(points.at(-1)).toEqual(ports.to);
  expect(displayRoute(model.scene, "bf", preview)).toBe(other);
  const scene = scenePrimitives(model, { colors: cssBoardColors, preview });
  expect(scene.some((item) => item.kind === "path" && item.points === points)).toBe(true);
  const traces = new TrafficTraces();
  traces.fromModel(model, ["ab", "bf"], preview);
  expect(traces.at(0, 0)).toMatchObject(points[0] ?? {});
  expect(traces.at(0, 1).x).toBeCloseTo(ports.to.x, 4);
  expect(traces.at(0, 1).y).toBeCloseTo(ports.to.y, 4);
  expect(exportDocument(model.doc)).toEqual(before);
  expect(displayRoute(model.scene, "ab")).toBe(route);
  traces.fromModel(model, ["ab", "bf"]);
  expect(traces.at(0, 0)).toMatchObject(ports.from);
  model.destroy();
});

it("zone preview moves its unlocked children and whole routes, but leaves a fixed child in place", () => {
  const model = fixture();
  const route = displayRoute(model.scene, "ab");
  model.scene.routes.set("ab", route);
  const fixed = linkPorts(model.scene, "bf")?.to;
  const preview = { ids: new Set(["host"]), dx: 32, dy: 40 };
  expect(previewNodes(model.scene, preview).has("a")).toBe(true);
  expect(previewNodes(model.scene, preview).has("fixed")).toBe(false);
  expect(displayRoute(model.scene, "ab", preview)).toEqual(
    route.map((point) => ({ x: point.x + 32, y: point.y + 40 })),
  );
  expect(displayRoute(model.scene, "bf", preview).at(-1)).toEqual(fixed);
  const original = scenePrimitives(model, { colors: cssBoardColors });
  const moved = scenePrimitives(model, { colors: cssBoardColors, preview });
  for (const id of ["a", "b", "fixed"]) {
    const a = original.find((item) => item.kind === "path" && item.nodeId === id);
    const b = moved.find((item) => item.kind === "path" && item.nodeId === id);
    if (a?.kind !== "path" || b?.kind !== "path") throw new Error("Fixture body is missing.");
    expect(b.points).toEqual(
      a.points.map((point) => ({
        x: point.x + (id === "fixed" ? 0 : 32),
        y: point.y + (id === "fixed" ? 0 : 40),
      })),
    );
  }
  model.destroy();
});

it("preview keeps fixed manual waypoints when both endpoints move", () => {
  const model = fixture();
  const link = model.scene.links.get("ab");
  if (!link) throw new Error("Fixture link is missing.");
  link.waypoints = [{ x: 280, y: -120 }];
  const preview = { ids: new Set(["a", "b"]), dx: 24, dy: 48 };
  expect(displayRoute(model.scene, "ab", preview)).toContainEqual({ x: 280, y: -120 });
  model.destroy();
});

it("path edits retain texture storage and record all changed rows across multiple updates", () => {
  const traces = new TrafficTraces();
  const paths = Array.from({ length: 600 }, (_, i) => [
    { x: 0, y: i },
    { x: 100, y: i },
  ]);
  traces.build(paths);
  const data = traces.data,
    bounds = traces.bounds,
    revision = traces.revision;
  paths[0] = [
    { x: 30, y: 40 },
    { x: 50, y: 60 },
    { x: 100, y: 0 },
  ];
  traces.update(paths);
  const firstRevision = traces.revision;
  paths[599] = [
    { x: 50, y: 599 },
    { x: 100, y: 599 },
  ];
  traces.update(paths);
  expect(traces.data).toBe(data);
  expect(traces.bounds).toBe(bounds);
  expect(traces.revision).toBe(firstRevision + 1);
  expect(traces.dataRows[0]).toBeGreaterThan(revision);
  expect(traces.dataRows.at(-1)).toBeGreaterThan(firstRevision);
  expect(traces.at(0, 0)).toMatchObject({ x: 30, y: 40 });
  expect(traces.at(300, 0)).toMatchObject({ x: 0, y: 300 });
  expect(traces.at(599, 0)).toMatchObject({ x: 50, y: 599 });
  const unchanged = traces.revision;
  const topology = traces.topologyRevision;
  traces.update(paths);
  expect(traces.revision).toBe(unchanged);
  paths[1] = [
    { x: 24, y: 1 },
    { x: 120, y: 1 },
  ];
  traces.update(paths);
  expect(traces.revision).toBeGreaterThan(unchanged);
  expect(traces.topologyRevision).toBe(topology);
  traces.update(paths, [false]);
  expect(traces.topologyRevision).toBe(topology);
  expect(traces.data[3]).toBe(0);
  paths[1] = Array.from({ length: 12 }, (_, i) => ({ x: i * 10, y: 1 }));
  traces.update(paths);
  expect(traces.topologyRevision).toBeGreaterThan(topology);
  expect(traces.data).not.toBe(data);
  expect(traces.at(1, 1)).toMatchObject({ x: 110, y: 1 });
  paths[1] = [];
  traces.update(paths);
  expect(traces.data[7]).toBe(0);
  expect([...traces.bounds.slice(4, 8)]).toEqual([0, 0, 0, 0]);
});

it("retained traffic follows route replies, document changes and a replacement scene", () => {
  const model = fixture();
  const traces = new TrafficTraces();
  const ids = ["ab", "bf"];
  const preview = { ids: new Set(["a"]), dx: 24, dy: 0 };
  traces.fromModel(model, ids, preview);
  const obstacles = traces.obstacles;
  traces.fromModel(model, ids, { ...preview, dx: 40 });
  expect(traces.obstacles).toBe(obstacles);
  expect(traces.obstacles[0]?.x).toBe(40);
  traces.fromModel(model, ids);
  expect(traces.obstacles[0]?.x).toBe(0);
  const ports = linkPorts(model.scene, "bf");
  if (!ports) throw new Error("Fixture ports are missing.");
  // A worker route can arrive without a document revision.
  model.scene.routes.set("bf", [ports.from, { x: 640, y: -200 }, ports.to]);
  traces.fromModel(model, ids);
  expect(traces.bounds[5]).toBe(-200);
  model.move(["a"], 80, 0);
  traces.fromModel(model, ids, preview);
  expect(traces.obstacles.map((bounds) => bounds.x)).toContain(104);
  const fresh = new TrafficTraces();
  fresh.fromModel(model, ids, preview);
  const activePaths = (value: TrafficTraces) =>
    ids.map((_, index) => {
      const header = value.data.slice(index * 4, index * 4 + 4);
      const first = header[0] ?? 0;
      const count = header[1] ?? 0;
      return [...header, ...value.data.slice(first * 4, (first + count) * 4)];
    });
  expect(activePaths(traces)).toEqual(activePaths(fresh));
  expect(traces.sizes).toEqual(fresh.sizes);
  const replacement = fixture();
  traces.fromModel(replacement, ids);
  fresh.fromModel(replacement, ids);
  expect(activePaths(traces)).toEqual(activePaths(fresh));
  expect(traces.obstacles[0]?.x).toBe(0);
  model.destroy();
  replacement.destroy();
});

it("move membership changes with the selection, zero delta and document lock state", () => {
  const model = fixture();
  const preview = { ids: new Set(["a"]), dx: 24, dy: 0 };
  expect(previewNodes(model.scene, preview).has("a")).toBe(true);
  expect(previewNodes(model.scene, preview).has("b")).toBe(false);
  expect(previewNodes(model.scene, { ...preview, dx: 0 }).has("a")).toBe(false);
  expect(previewNodes(model.scene, { ...preview, ids: new Set(["b"]) }).has("a")).toBe(false);
  roots(model.doc).nodes.get("a")?.set("locked", true);
  expect(previewNodes(model.scene, preview).has("a")).toBe(false);
  model.destroy();
});

it("a part parent moves only itself, while a zone ancestor moves all unlocked descendants", () => {
  const model = fixture();
  roots(model.doc).nodes.get("b")?.set("parent", "a");
  const ports = linkPorts(model.scene, "ab");
  if (!ports) throw new Error("Fixture ports are missing.");
  const preview = { ids: new Set(["a"]), dx: 24, dy: 0 };
  expect(previewNodes(model.scene, preview).has("a")).toBe(true);
  expect(previewNodes(model.scene, preview).has("b")).toBe(false);
  expect(displayRoute(model.scene, "ab", preview).at(-1)).toEqual(ports.to);
  model.move(preview.ids, preview.dx, preview.dy);
  expect(model.scene.nodes.get("a")?.x).toBe(24);
  expect(model.scene.nodes.get("b")?.x).toBe(400);
  const zonePreview = { ...preview, ids: new Set(["host"]) };
  expect(previewNodes(model.scene, zonePreview).has("b")).toBe(true);
  model.move(zonePreview.ids, zonePreview.dx, zonePreview.dy);
  expect(model.scene.nodes.get("b")?.x).toBe(424);
  model.destroy();
});

it("the same drag preview follows live document edits and matches each committed move", () => {
  const model = fixture();
  const preview = { ids: new Set(["host", "missing"]), dx: 24, dy: 40 };
  const traces = new TrafficTraces();
  const ids = ["ab", "bf"];
  const records = roots(model.doc).nodes;
  const edits = [
    () => {},
    () => records.get("host")?.set("locked", true),
    () => records.get("a")?.set("locked", true),
    () => records.get("fixed")?.set("locked", false),
    () => records.get("b")?.set("parent", null),
    () => records.get("b")?.set("parent", "a"),
    () => records.delete("fixed"),
  ];
  for (const edit of edits) {
    // Render before and after each edit without replacing the preview or its selection.
    scenePrimitives(model, { colors: cssBoardColors, preview });
    traces.fromModel(model, ids, preview);
    edit();
    const before = new Map(
      [...model.scene.nodes].map(([id, node]) => [id, { x: node.x, y: node.y }]),
    );
    const moving = previewNodes(model.scene, preview);
    const shapes = scenePrimitives(model, { colors: cssBoardColors, preview });
    traces.fromModel(model, ids, preview);
    const displayed = new Map<string, { x: number; y: number }>();
    for (const [index, node] of [...model.scene.nodes.values()]
      .filter((node) => node.kind === "part")
      .entries()) {
      const shape = shapes.find((item) => item.kind === "path" && item.nodeId === node.id);
      if (shape?.kind !== "path") throw new Error("Fixture body is missing.");
      const point = {
        x: Math.min(...shape.points.map((value) => value.x)),
        y: Math.min(...shape.points.map((value) => value.y)),
      };
      displayed.set(node.id, point);
      expect(traces.obstacles[index]).toMatchObject(point);
    }
    expect(moving.has("missing")).toBe(false);
    model.move(preview.ids, preview.dx, preview.dy, false);
    for (const [id, node] of model.scene.nodes) {
      const previous = before.get(id);
      if (!previous) throw new Error("Fixture position is missing.");
      expect(moving.has(id)).toBe(node.x !== previous.x || node.y !== previous.y);
      if (node.kind === "part") expect(displayed.get(id)).toEqual({ x: node.x, y: node.y });
    }
  }
  model.destroy();
});
