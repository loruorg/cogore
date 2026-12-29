import type { PartSpec } from "@cogore/schema";
import { afterEach, expect, it, vi } from "vitest";
import database from "../../../content/catalog/parts/db.postgres.json";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import { createDocument } from "../doc/document";
import { BoardModel } from "../model/board";
import { SCENE_FLOATS, SceneBuffer } from "./gl-scene";
import { ROLE } from "./node-state";
import { type BoardColors, type DisplayOptions, type Primitive, scenePrimitives } from "./scene";
import { SceneCache } from "./scene-cache";
import { cssBoardColors } from "./svg";

afterEach(() => vi.unstubAllGlobals());

function setup() {
  vi.stubGlobal("document", {
    createElement: () => ({
      getContext: () => ({
        clearRect() {},
        fillRect() {},
        getImageData: () => {
          throw new Error("Renderer color readback is forbidden.");
        },
      }),
    }),
  });
  return new SceneBuffer();
}
function path(points: [number, number][]): Primitive {
  return {
    kind: "path",
    points: points.map(([x, y]) => ({ x, y })),
    color: "#64788c",
    width: 2,
    reserve: 4,
  };
}
function visible(scene: SceneBuffer) {
  scene.grid.query(-100000, -100000, 200000, 200000);
  return Array.from(scene.grid.visible.slice(0, scene.grid.count), (id) => [
    ...scene.data.slice(id * SCENE_FLOATS, (id + 1) * SCENE_FLOATS),
  ]);
}

it("smooths only polygon boundaries and carries the state owner into every fill triangle", () => {
  const scene = setup();
  scene.build([
    {
      kind: "path",
      color: "#ffffff",
      fill: "#204060",
      width: 0,
      closed: true,
      points: [
        { x: 0, y: 0 },
        { x: 60, y: 0 },
        { x: 80, y: 20 },
        { x: 60, y: 40 },
        { x: 0, y: 40 },
      ],
      slot: 7,
      role: ROLE.body,
    },
  ]);
  const triangles = visible(scene).filter((row) => row[4] === 2);
  expect(triangles.map((row) => row.slice(12, 15))).toEqual([
    [1, 0, 1],
    [1, 0, 0],
    [1, 1, 0],
  ]);
  for (const row of triangles) {
    expect(row[7]).toBe(0);
    expect(row.slice(20, 24)).toEqual([7, ROLE.body, 0, 0]);
  }
});

it("packs a drag shadow as a soft rounded box with its blur, and a rounded outline as one shape", () => {
  const scene = setup();
  scene.build([
    {
      kind: "path",
      color: "#000000",
      fill: "#000000",
      width: 0,
      closed: true,
      blur: 4,
      radius: 10,
      points: [
        { x: 0, y: 0 },
        { x: 144, y: 0 },
        { x: 144, y: 88 },
        { x: 0, y: 88 },
      ],
      slot: 2,
      role: ROLE.shadow,
    },
  ]);
  const rows = visible(scene);
  expect(rows).toHaveLength(1);
  expect(rows[0]?.slice(0, 8)).toEqual([0, 0, 144, 88, 4, 10, 4, 0]);
  expect(rows[0]?.slice(20, 24)).toEqual([2, ROLE.shadow, 0, 4]);
  // A filled and stroked rounded box is two instances: the fill and the outline.
  const box = setup();
  box.build([
    {
      kind: "path",
      color: "#ffffff",
      fill: "#141414",
      width: 1,
      closed: true,
      radius: 10,
      points: [
        { x: 0, y: 0 },
        { x: 144, y: 0 },
        { x: 144, y: 88 },
        { x: 0, y: 88 },
      ],
    },
  ]);
  expect(visible(box).map((row) => row.slice(0, 7))).toEqual([
    [0, 0, 144, 88, 1, 10, -1],
    [0, 0, 144, 88, 1, 10, 1],
  ]);
});

it("a changing trace retains later geometry and removes unused slots from both wide and cell views", () => {
  const scene = setup();
  const rest = Array.from({ length: 400 }, (_, i) =>
    path([
      [100 + i, 0],
      [100 + i, 80],
    ]),
  );
  scene.build([
    path([
      [0, 0],
      [40, 0],
    ]),
    ...rest,
  ]);
  const data = scene.data;
  const tail = data.slice(4 * SCENE_FLOATS);
  const index = vi.spyOn(scene.grid, "add");
  const bent = path([
    [0, 0],
    [20, 20],
    [40, 0],
  ]);
  scene.build([bent, ...rest]);
  expect(scene.data).toBe(data);
  expect(scene.data.slice(4 * SCENE_FLOATS)).toEqual(tail);
  expect(index.mock.calls.every(([id]) => id < 4)).toBe(true);
  expect([...scene.dirtyRows].filter(Boolean)).toHaveLength(1);
  expect(visible(scene)).toHaveLength(402);
  scene.grid.query(-10, -10, 50, 50);
  expect([...scene.grid.visible.slice(0, scene.grid.count)].filter((id) => id < 4)).toEqual([0, 1]);
  scene.build([
    path([
      [0, 0],
      [40, 0],
    ]),
    ...rest,
  ]);
  expect(visible(scene)).toHaveLength(401);
  expect([...scene.grid.visible.slice(0, scene.grid.count)]).not.toContain(1);
});

it("growth, removal and reordered primitives match a fresh ordered scene without old segments", () => {
  const scene = setup();
  const fixed = path([
    [300, 0],
    [300, 80],
  ]);
  const short = path([
    [0, 0],
    [40, 0],
  ]);
  const long = path(Array.from({ length: 10 }, (_, i) => [i * 8, (i % 2) * 8]));
  for (const items of [
    [short, fixed],
    [long, fixed],
    [fixed, short],
    [fixed],
    [],
    [short, fixed],
  ]) {
    scene.build(items);
    const fresh = new SceneBuffer();
    fresh.build(items);
    expect(visible(scene)).toEqual(visible(fresh));
  }
});

it("group reuse stays exact when an empty primitive changes paint positions without GPU positions", () => {
  const scene = setup();
  const model = new BoardModel(createDocument(), new Map([[api.id, api as PartSpec]]));
  const ids = [model.addPart(api.id, { x: 0, y: 0 }), model.addPart(api.id, { x: 400, y: 0 })];
  const cache = new SceneCache();
  const first = path([
    [0, 0],
    [40, 0],
  ]);
  const last = path([
    [400, 0],
    [480, 0],
  ]);
  const changed = path([
    [400, 0],
    [440, 40],
    [480, 0],
  ]);
  const empty: Primitive = { kind: "path", points: [], color: "#64788c", width: 2 };
  const a = [first];
  const b = [last];
  for (const groups of [
    [a, b],
    [[empty, first], b],
    [[empty, first], [changed]],
    [a, b],
  ]) {
    const items = cache.output();
    for (const [index, group] of groups.entries()) {
      const node = model.scene.nodes.get(ids[index] ?? "");
      if (!node) throw new Error("Fixture part is missing.");
      cache.keepNode(node, 0, 0, false, 1, group);
      items.push(...group);
    }
    scene.build(items);
    const reference = new SceneBuffer();
    reference.build([...items]);
    expect(visible(scene)).toEqual(visible(reference));
  }
  model.destroy();
});

it("retained object groups preserve fresh GPU geometry through skipped frames, growth, and removal", () => {
  const gpu = setup();
  const model = new BoardModel(
    createDocument(),
    new Map([api, database].map((p) => [p.id, p as PartSpec])),
  );
  const first = model.addPart(api.id, { x: 0, y: 0 });
  const second = model.addPart(database.id, { x: 400, y: 0 });
  const link = model.connect(first, second);
  model.select([]);
  const cache = new SceneCache();
  const options: DisplayOptions = {
    colors: Object.fromEntries(
      Object.keys(cssBoardColors).map((key) => [key, "#64788c"]),
    ) as BoardColors,
    zoom: 0.1,
  };
  const verify = () => {
    const cached = scenePrimitives(model, options, cache);
    const fresh = scenePrimitives(model, options);
    // Exercise the ungrouped placement tail without requiring the label atlas in this test.
    const tail = path([
      [900, 0],
      [950, 0],
    ]);
    cached.push(tail);
    fresh.push(tail);
    gpu.build(cached);
    const reference = new SceneBuffer();
    reference.build(fresh);
    expect(visible(gpu)).toEqual(visible(reference));
  };
  verify();
  verify();
  options.preview = { ids: new Set([first]), dx: 20, dy: 40 };
  // A busy GPU can skip two scene generations while both output arrays are reused.
  scenePrimitives(model, options, cache);
  options.preview = { ...options.preview, dx: 40 };
  scenePrimitives(model, options, cache);
  verify();
  delete options.preview;
  model.scene.routes.set(
    link,
    Array.from({ length: 20 }, (_, i) => ({ x: i * 20, y: (i % 2) * 20 })),
  );
  verify();
  model.select([second]);
  verify();
  model.delete([first]);
  verify();
  model.delete([second]);
  verify();
  model.addPart(api.id, { x: 600, y: 100 });
  verify();
  model.destroy();
});
