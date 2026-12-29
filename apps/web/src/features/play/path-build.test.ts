import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { BoardModel, createDocument, simulationSnapshot } from "@cogore/board";
import type { BoardSnapshot, LevelSpec, PartSpec, PriceTable } from "@cogore/schema";
import { expect, test } from "vitest";
import {
  applyBoard,
  buildState,
  editCount,
  isLargeBoard,
  LONG_LIST,
  type PathBuildPolicy,
  partGroups,
  partPrice,
  partSettings,
  pathName,
  pathPartDetail,
  pathPartName,
  rackRailLayout,
  routeStatus,
  routeSummary,
  setKnob,
  setLinkPresent,
  setPartPresent,
  setPartSetting,
  setPartsPresent,
  valueKey,
  withLayout,
} from "./path-build";

const content = process.env.COGORE_PATH_CONTROLS_CONTENT_DIR ?? "packages/content";
const load = <T>(file: string): T => JSON.parse(readFileSync(resolve(content, file), "utf8")) as T;
const level = load<LevelSpec>("levels/light/light-01.json");
if (level.lab?.kind !== "path") throw new Error("Wrong Light fixture.");
const source = level.lab.source;
const catalog = Object.values(
  load<{ parts: Record<string, PartSpec> }>("catalog/path/extension.json").parts,
);

/**
 * The Build choice fixture of the engine tests: the microwave link is a candidate that
 * the player draws, the towers are optional and cost 900 USD/mo each.
 */
const microwave = level.given.connections.find((link) => link.id === "lightRadioC1");
if (!microwave) throw new Error("Missing microwave link.");
const given: BoardSnapshot = {
  ...level.given,
  connections: level.given.connections.filter((link) => link.id !== "lightRadioC1"),
  zones: [
    {
      id: "lightOps0001",
      type: "zone.region",
      x: 0,
      y: 0,
      w: 100,
      h: 100,
      parent: null,
      props: { detector: "slow" },
      locked: false,
    },
  ],
};
const policy: PathBuildPolicy = {
  optionalParts: ["lightRadio01", "lightRadio02"],
  candidateConnections: [{ connection: microwave, segmentId: "microwaveWire", length: "explicit" }],
  routes: [{ slot: "microwave", routeIds: ["microwave", "glass"] }],
  knobs: [
    {
      owner: "lightOps0001",
      prop: "detector",
      values: { slow: { detectPs: "20000000000" }, fast: { detectPs: "1000000000" } },
    },
  ],
  prices: [{ partType: "geo.tower", prop: "altitudeMm", value: "100000", usdPerMonth: 900 }],
};
const drawn = setLinkPresent(given, given, policy, "lightRadioC1", true);
const states = (board: BoardSnapshot) =>
  routeStatus(source, policy, board).map((slot) => [
    slot.slot,
    slot.routes.map((row) => `${row.id}:${row.state}`),
  ]);

test("the board is the only state of the Build choices", () => {
  const initial = buildState(given, given, policy);
  expect(initial.parts.map((row) => [row.id, row.present])).toEqual([
    ["lightRadio01", true],
    ["lightRadio02", true],
  ]);
  expect(initial.links).toEqual([
    {
      id: "lightRadioC1",
      from: "lightRadio01",
      to: "lightRadio02",
      candidate: true,
      present: false,
      ready: true,
    },
  ]);
  expect(initial.knobs.map((row) => [row.ownerType, row.value])).toEqual([["zone.region", "slow"]]);
  expect(buildState(drawn, given, policy).links[0]?.present).toBe(true);
  // A link that the player draws on the board counts when its ports match.
  const byPorts = { ...given, connections: [...given.connections, { ...microwave, id: "p77" }] };
  expect(buildState(byPorts, given, policy).links[0]?.present).toBe(true);
  expect(buildState(byPorts, given, policy).extra).toEqual([]);
  const odd = {
    ...given,
    connections: [
      ...given.connections,
      { ...microwave, id: "p78", from: { node: "lightGlass01", port: "a" } },
    ],
  };
  expect(buildState(odd, given, policy).extra).toEqual(["p78"]);
  expect(setLinkPresent(byPorts, given, policy, "lightRadioC1", false).connections).toEqual(
    given.connections,
  );
});

test("a drawn candidate carries its slot and the glass route is the backup", () => {
  expect(states(given)).toEqual([["microwave", ["microwave:missing", "glass:used"]]]);
  expect(states(drawn)).toEqual([["microwave", ["microwave:used", "glass:backup"]]]);
  const noTower = setPartPresent(drawn, given, "lightRadio01", false);
  expect(noTower.connections.map((link) => link.id)).toEqual(["lightGlassC1"]);
  expect(states(noTower)).toEqual([["microwave", ["microwave:missing", "glass:used"]]]);
  const state = buildState(noTower, given, policy);
  expect(state.parts[0]?.present).toBe(false);
  expect(state.links[0]?.ready).toBe(false);
  // The candidate cannot be drawn while a tower is gone.
  expect(setLinkPresent(noTower, given, policy, "lightRadioC1", true)).toBe(noTower);
  // A part that comes back has its given place and no drawn link.
  const back = setPartPresent(noTower, given, "lightRadio01", true);
  expect(back).toEqual(given);
});

test("removed optional parts restore their given links", () => {
  const full: PathBuildPolicy = { optionalParts: ["lightRadio01"] };
  const removed = setPartPresent(level.given, level.given, "lightRadio01", false);
  expect(removed.connections.map((link) => link.id)).toEqual(["lightGlassC1"]);
  expect(buildState(removed, level.given, full).parts[0]?.present).toBe(false);
  expect(setPartPresent(removed, level.given, "lightRadio01", true)).toEqual(level.given);
});

test("a knob keeps the type of the given value and rejects unknown values", () => {
  const fast = setKnob(
    given,
    policy.knobs?.[0] as NonNullable<PathBuildPolicy["knobs"]>[0],
    "fast",
  );
  expect(fast.zones[0]?.props.detector).toBe("fast");
  expect(setKnob(given, { owner: "lightOps0001", prop: "detector", values: {} }, "fast")).toBe(
    given,
  );
  const tower = setKnob(
    given,
    { owner: "lightRadio01", prop: "altitudeMm", values: { "200000": {}, "100000": {} } },
    "200000",
  );
  expect(tower.parts.find((part) => part.id === "lightRadio01")?.props.altitudeMm).toBe(200_000);
  expect([valueKey(100_000), valueKey(0.5), valueKey(true), valueKey(["a", "b"])]).toEqual([
    "100000",
    "0.5",
    "true",
    "a,b",
  ]);
  // A knob value with a preferred route puts that route first.
  const prefer = {
    owner: "lightOps0001",
    prop: "detector",
    values: { slow: {}, glass: { routes: [{ slot: "microwave", routeId: "glass" }] } },
  };
  const routed = { ...policy, knobs: [prefer] };
  const status = (board: BoardSnapshot) =>
    routeStatus(source, routed, board).map((slot) => slot.routes.map((row) => row.state));
  expect(status(drawn)).toEqual([["used", "backup"]]);
  expect(routeStatus(source, routed, setKnob(drawn, prefer, "glass"))[0]?.routes).toEqual([
    { id: "glass", state: "used" },
    { id: "microwave", state: "backup" },
  ]);
});

test("edits count changed settings, links and parts but not positions", () => {
  const knob = policy.knobs?.[0] as NonNullable<PathBuildPolicy["knobs"]>[0];
  expect(editCount(given, given)).toBe(0);
  const moved = {
    ...given,
    parts: given.parts.map((part) => ({ ...part, x: part.x + 40 })),
    zones: given.zones.map((zone) => ({ ...zone, x: 8, w: 300 })),
  };
  expect(editCount(given, moved)).toBe(0);
  expect(editCount(given, setKnob(given, knob, "fast"))).toBe(1);
  expect(editCount(given, drawn)).toBe(1);
  const longer = {
    ...given,
    connections: given.connections.map((link) => ({ ...link, lengthM: 1_100_000 })),
  };
  expect(editCount(given, longer)).toBe(1);
  // One removed tower: the part and nothing else (its link was not given).
  expect(editCount(given, setPartPresent(given, given, "lightRadio02", false))).toBe(1);
  expect(
    editCount(level.given, setPartPresent(level.given, level.given, "lightRadio02", false)),
  ).toBe(2);
});

test("a setting price replaces the catalog price of the part", () => {
  const prices: PriceTable = {
    version: "test",
    currency: "USD",
    items: { "path.geo.tower": { unit: "month", usd: 50 } },
  };
  const tower = given.parts.find((part) => part.id === "lightRadio01");
  if (!tower) throw new Error("Missing tower.");
  expect(partPrice(policy, tower, catalog, prices)).toBe(900);
  expect(partPrice(undefined, tower, catalog, prices)).toBe(50);
  expect(partPrice(policy, { ...tower, props: { altitudeMm: 1 } }, catalog, prices)).toBe(50);
});

test("applyBoard changes the document in one undo step and keeps what stays", () => {
  const doc = createDocument(given, { levelId: level.id, seed: level.seed });
  const model = new BoardModel(doc, new Map(catalog.map((part) => [part.id, part])), {
    ...level,
    type: "build",
    given,
  });
  const knob = policy.knobs?.[0] as NonNullable<PathBuildPolicy["knobs"]>[0];
  const next = setKnob(setPartPresent(drawn, given, "lightRadio02", false), knob, "fast");
  applyBoard(model, drawn, given);
  expect(simulationSnapshot(doc)).toEqual(drawn);
  applyBoard(model, next, given);
  expect(simulationSnapshot(doc)).toEqual(next);
  applyBoard(model, given, given);
  expect(simulationSnapshot(doc)).toEqual(given);
  model.undo();
  expect(simulationSnapshot(doc)).toEqual(next);
  model.undo();
  expect(simulationSnapshot(doc)).toEqual(drawn);
  model.editingEnabled.value = false;
  expect(() => applyBoard(model, given, given)).toThrow(/Pause/u);
  model.destroy();
  doc.destroy();
});

test("Path ids read as plain words unless the level names them", () => {
  expect(
    [
      "hw.l1.delay",
      "hw.dram.delay",
      "hw.nic.25g",
      "metal06.nvme.gen4",
      "glassBackup",
      "fast",
      "hw.nvme.read-75us",
    ].map((id) => pathName(id)),
  ).toEqual(["L1", "DRAM", "NIC 25G", "NVMe gen4", "Glass backup", "Fast", "NVMe read 75 \u00b5s"]);
  expect(pathName("fast", { fast: "Fast detector" })).toBe("Fast detector");
  expect(pathName("hw", null)).toBe("hw");
});

/** fabric-08: 64 GPUs in 8 servers, a leaf per server and a leaf per rail, 4 spines. */
const fabric08 = load<LevelSpec>("levels/fabric/fabric-08.json");
const fabric08Policy = load<Record<string, { baseline: BoardSnapshot; build: PathBuildPolicy }>>(
  "path/fabric-08/board-policies.json",
)["fabric-08"];
if (fabric08.lab?.kind !== "path" || !fabric08Policy) throw new Error("Wrong fabric-08 fixture.");
const fabric08Source = fabric08.lab.source;
const large = fabric08Policy.baseline;

test("large Build boards group optional parts by server, by rail and by kind", () => {
  const state = buildState(large, large, fabric08Policy.build);
  expect(state.parts.length).toBeGreaterThan(LONG_LIST);
  const groups = partGroups(state.parts, large);
  expect(groups.map((group) => [group.kind, group.configuration, group.rows.length])).toEqual([
    ["server", "leaf", 8],
    ["rail", "leaf", 8],
    ["kind", "spine", 3],
  ]);
  const [server, rail] = groups;
  expect(server?.rows.map((row) => row.place)).toEqual(
    ["A", "B", "C", "D", "E", "F", "G", "H"].map((name) => `fab08Srv${name}xxx`),
  );
  expect(rail?.rows.map((row) => row.place)).toEqual([1, 2, 3, 4, 5, 6, 7, 8]);
  // One change removes a whole plan and its links; adding it back restores them.
  const ids = server?.rows.map(({ row }) => row.id) ?? [];
  const railPlan = setPartsPresent(large, large, ids, false);
  expect(railPlan.parts).toHaveLength(large.parts.length - 8);
  expect(railPlan.connections.some((link) => ids.includes(link.from.node))).toBe(false);
  expect(
    partGroups(buildState(railPlan, large, fabric08Policy.build).parts, large)[0]?.rows.filter(
      ({ row }) => row.present,
    ),
  ).toHaveLength(0);
  const back = setPartsPresent(railPlan, large, ids, true);
  expect(back.parts.map((part) => part.id).sort()).toEqual(
    large.parts.map((part) => part.id).sort(),
  );
  expect(back.connections.map((link) => link.id).sort()).toEqual(
    large.connections.map((link) => link.id).sort(),
  );
});

test("a long route list counts the slots with a route, a backup and none", () => {
  const all = routeStatus(fabric08Source, fabric08Policy.build, large);
  expect(all.length).toBeGreaterThan(LONG_LIST);
  expect(routeSummary(all)).toEqual({ total: 64, routed: 64, backup: 64, missing: 0 });
  const groups = partGroups(buildState(large, large, fabric08Policy.build).parts, large);
  const without = (kind: string) =>
    groups
      .filter((group) => group.kind === kind)
      .flatMap((group) => group.rows.map(({ row }) => row.id));
  // The reference: rail leaves and one spine. Every ring edge stays inside its rail leaf.
  const reference = setPartsPresent(
    large,
    large,
    [...without("server"), ...without("kind")],
    false,
  );
  expect(routeSummary(routeStatus(fabric08Source, fabric08Policy.build, reference))).toEqual({
    total: 64,
    routed: 64,
    backup: 0,
    missing: 0,
  });
  // No leaf at all: no slot has a route.
  const none = setPartsPresent(large, large, [...without("server"), ...without("rail")], false);
  expect(routeSummary(routeStatus(fabric08Source, fabric08Policy.build, none))).toEqual({
    total: 64,
    routed: 0,
    backup: 0,
    missing: 64,
  });
});

test("the rack and rail layout puts each server in a row and each rail in a column", () => {
  expect(isLargeBoard(large)).toBe(true);
  expect(isLargeBoard(given)).toBe(false);
  const boxes = rackRailLayout(large);
  if (!boxes) throw new Error("Missing layout.");
  const board = withLayout(large, boxes);
  const at = (id: string) => board.parts.find((part) => part.id === id) ?? { x: NaN, y: NaN };
  const zone = (id: string) => board.zones.find((row) => row.id === id);
  // GPU k of each server shares a column with rail leaf k, under it.
  for (const k of [0, 3, 7]) {
    const column = new Set(["A", "D", "H"].map((s) => at(`fab08Gpu${s}${k}xx`).x));
    expect(column.size).toBe(1);
    expect(at(`fab08Rail${k}xx`).x).toBe(at(`fab08GpuA${k}xx`).x);
    expect(at(`fab08Rail${k}xx`).y).toBeGreaterThan(at(`fab08GpuH${k}xx`).y);
  }
  // The leaf of a server is at the end of its row.
  expect(at("fab08TorCxxx").y).toBe(at("fab08GpuC0xx").y);
  expect(at("fab08TorCxxx").x).toBeGreaterThan(at("fab08GpuC7xx").x);
  // No two packages overlap, and every part stays inside its zone.
  const parts = board.parts;
  for (const [i, a] of parts.entries())
    for (const b of parts.slice(i + 1))
      expect(Math.abs(a.x - b.x) >= 144 || Math.abs(a.y - b.y) >= 88, `${a.id} ${b.id}`).toBe(true);
  for (const part of parts) {
    const parent = part.parent ? zone(part.parent) : undefined;
    if (!parent) continue;
    expect(part.x).toBeGreaterThanOrEqual(parent.x);
    expect(part.x + 144).toBeLessThanOrEqual(parent.x + parent.w);
    expect(part.y).toBeGreaterThanOrEqual(parent.y);
    expect(part.y + 88).toBeLessThanOrEqual(parent.y + parent.h);
  }
  // Only positions change.
  const strip = (row: BoardSnapshot) => ({
    ...row,
    parts: row.parts.map(({ x: _x, y: _y, ...rest }) => rest),
    zones: row.zones.map(({ x: _x, y: _y, w: _w, h: _h, ...rest }) => rest),
  });
  expect(strip(board)).toEqual(strip(large));
  // A board with no server rows keeps its own layout.
  expect(rackRailLayout(given)).toBeNull();
});

/** light-10: cities with a role from the level catalog; metal-04: a core with a setting. */
const quorum = load<LevelSpec>("levels/light/light-10.json");
const quorumCatalog = Object.values(
  load<{ parts: Record<string, PartSpec> }>("path/light-10/extension.json").parts,
);
const quorumPolicy = load<Record<string, { build: PathBuildPolicy }>>(
  "path/light-10/board-policies.json",
)["light-10"];
const quorumNames = load<{ options: Record<string, string> }>(
  "text/en/levels/light/light-10.json",
).options;
test("part settings that the level text names show with their names", () => {
  if (!quorumPolicy) throw new Error("Missing light-10 policy.");
  const rows = partSettings(quorum.given, quorumCatalog, quorumPolicy.build, quorumNames);
  expect(rows.map((row) => [row.part.id, row.key, row.value, row.values])).toEqual(
    quorum.given.parts.map((part) => [part.id, "role", part.props.role, []]),
  );
  expect(rows.filter((row) => row.value === "users")).toHaveLength(2);
  // The role is fixed in this level: a change does nothing.
  const first = rows[0];
  if (!first) throw new Error("Missing role row.");
  expect(setPartSetting(quorum.given, first, "users")).toBe(quorum.given);
  // With no names in the level text, nothing shows.
  expect(partSettings(quorum.given, quorumCatalog, quorumPolicy.build, null)).toEqual([]);
  // An editable setting can change, inside its list only.
  const editable = { ...first, values: ["users", "replica"] };
  const changed = setPartSetting(quorum.given, editable, "users");
  expect(changed.parts.find((part) => part.id === first.part.id)?.props.role).toBe("users");
  expect(setPartSetting(quorum.given, editable, "leader")).toBe(quorum.given);
  // Names on the package.
  expect(pathPartDetail({ role: "replica" }, quorumNames)).toBe("Replica");
  expect(pathPartDetail({ role: "users" }, quorumNames)).toBe("Users");
  const core = load<{ options: Record<string, string> }>("text/en/levels/metal/metal-04.json");
  expect(pathPartDetail({ configuration: "8m" }, core.options)).toBe("8 MiB per core");
  expect(pathPartDetail({ configuration: "200ns" })).toBe("200 ns");
  expect(pathPartDetail({})).toBe("");
  expect(pathPartName("hw.gpu.h100")).toBe("GPU (H100)");
  expect(pathPartName("geo.city")).toBe("City");
});
