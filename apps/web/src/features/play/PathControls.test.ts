import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import type { BoardSnapshot, LevelSpec, PathSelection } from "@cogore/schema";
import { isValidElement, type ReactNode } from "react";
import { expect, test } from "vitest";
import {
  initialPathSelection,
  PathControls,
  type PathPolicy,
  pathControlBoard,
  validPathSelection,
} from "./PathControls";

const content = process.env.COGORE_PATH_CONTROLS_CONTENT_DIR ?? "packages/content";
const load = <T>(file: string): T => JSON.parse(readFileSync(resolve(content, file), "utf8")) as T;
const level = load<LevelSpec>("levels/light/light-07.json");
if (level.id !== "light-07" || level.lab?.kind !== "path")
  throw new Error("Wrong Light control fixture.");
const source = level.lab.source;
const policy = load<Record<string, PathPolicy>>("path/light-07/board-policies.json")["light-07"];
if (!policy) throw new Error("Missing Light control policy.");
const checkedPolicy = policy;
const request = (kind: "naive" | "ref" | "alt") =>
  load<{ board: BoardSnapshot; selection: PathSelection }>(
    `levels/light/light-07.${kind}.request.json`,
  );
function selection(distance: number, factor: number): PathSelection {
  return {
    controls: [
      { kind: "distance", controlId: "distance", valueUm: distance },
      { kind: "routeFactor", controlId: "fiberFactor", valuePpm: factor },
    ],
  };
}
function length(board: BoardSnapshot) {
  const wire = board.connections.find((row) => row.id === "lightFiberC7");
  if (!wire) throw new Error("Missing fiber fixture wire.");
  return wire.lengthM;
}

test("the initial selection preserves the actual given and naive Light-07 design", () => {
  const initial = initialPathSelection(source);
  expect(initial).toEqual(selection(1_000_000_000_000, 1_000_000));
  expect(initial).toEqual(request("naive").selection);
  expect(pathControlBoard(level.given, source, checkedPolicy, initial)).toEqual(level.given);
  expect(level.given).toEqual(request("naive").board);
});
test.each(["ref", "alt"] as const)(
  "the %s selection reproduces the exact checked author board",
  (kind) => {
    const expected = request(kind);
    expect(validPathSelection(source, expected.selection)).toBe(true);
    const board = pathControlBoard(level.given, source, checkedPolicy, expected.selection);
    expect(board).toEqual(expected.board);
    expect(length(board)).toBe(kind === "ref" ? 3_000_000 : 2_025_000);
    expect(board.connections.find((row) => row.id === "lightLaserC7")?.lengthM).toBeUndefined();
  },
);
test("independent projections preserve every input and do not share mutable board state", () => {
  const inputs = structuredClone({ board: level.given, source, policy: checkedPolicy });
  const before = structuredClone(inputs);
  const first = pathControlBoard(
    inputs.board,
    inputs.source,
    inputs.policy,
    request("ref").selection,
  );
  const second = pathControlBoard(
    inputs.board,
    inputs.source,
    inputs.policy,
    request("alt").selection,
  );
  expect(inputs).toEqual(before);
  first.parts[0]!.props.changed = 1;
  first.connections[0]!.lengthM = 7;
  expect(second).toEqual(request("alt").board);
  expect(inputs).toEqual(before);
  const next = initialPathSelection(source);
  next.controls.splice(0, 1);
  expect(initialPathSelection(source)).toEqual(request("naive").selection);
});
test("integer geometry uses half-up rounding at one micrometer", () => {
  const small = structuredClone(source);
  const distance = small.controls.find((row) => row.kind === "distance");
  const factor = small.controls.find((row) => row.kind === "routeFactor");
  if (distance?.kind !== "distance" || factor?.kind !== "routeFactor")
    throw new Error("Missing controls.");
  Object.assign(distance, { minUm: 1, maxUm: Number.MAX_SAFE_INTEGER, stepUm: 1 });
  Object.assign(factor, { minPpm: 1, maxPpm: 1_500_000, stepPpm: 1 });
  for (const [ppm, micrometers] of [
    [499_999, 0],
    [500_000, 1],
    [1_499_999, 1],
    [1_500_000, 2],
  ]) {
    expect(length(pathControlBoard(level.given, small, checkedPolicy, selection(1, ppm!)))).toBe(
      micrometers! / 1_000_000,
    );
  }
  expect(() =>
    pathControlBoard(
      level.given,
      small,
      checkedPolicy,
      selection(Number.MAX_SAFE_INTEGER, 1_500_000),
    ),
  ).toThrow(/exact range/u);
});
test("exact range endpoints pass while blank, unsafe, fractional and off-step values reject", () => {
  for (const values of [
    [500_000_000_000, 1_000_000],
    [6_000_000_000_000, 1_500_000],
  ]) {
    expect(validPathSelection(source, selection(values[0]!, values[1]!))).toBe(true);
  }
  for (const [distance, factor] of [
    [Number.NaN, 1_000_000],
    [1_000_000_000_000, Number.NaN],
    [Infinity, 1_000_000],
    [Number.MAX_SAFE_INTEGER + 1, 1_000_000],
    [499_999_999_999, 1_000_000],
    [6_000_000_000_001, 1_000_000],
    [1_000_000_000_000, 999_999],
    [1_000_000_000_000, 1_500_001],
    [1_000_000_000_001, 1_000_000],
    [1_000_000_000_000, 1_000_001],
    [1_000_000_000_000.5, 1_000_000],
    [1_000_000_000_000, 1_000_000.5],
  ]) {
    const value = selection(distance!, factor!);
    expect(validPathSelection(source, value)).toBe(false);
    expect(() => pathControlBoard(level.given, source, checkedPolicy, value)).toThrow();
  }
});
test("missing, unknown, duplicate and wrong-kind controls reject", () => {
  const valid = request("ref").selection;
  const bad: unknown[] = [
    null,
    {},
    { controls: [] },
    { controls: [null] },
    { controls: [valid.controls[0]] },
    { controls: [valid.controls[0], valid.controls[0]] },
    { controls: [...valid.controls, { kind: "distance", controlId: "unknown", valueUm: 1 }] },
    {
      controls: [
        { kind: "distance", controlId: "unknown", valueUm: 3_000_000_000_000 },
        valid.controls[1],
      ],
    },
    {
      controls: [
        { kind: "routeFactor", controlId: "distance", valuePpm: 1_000_000 },
        valid.controls[1],
      ],
    },
  ];
  for (const value of bad) expect(validPathSelection(source, value as PathSelection)).toBe(false);
});
test("missing or unsupported source and mirror geometry reject before a board is returned", () => {
  const missing = structuredClone(source);
  missing.distances = [];
  expect(() => initialPathSelection(missing)).toThrow();
  const absentGeometry = structuredClone(source);
  absentGeometry.geometries = [];
  expect(() => initialPathSelection(absentGeometry)).toThrow();
  const badPolicy = structuredClone(checkedPolicy);
  badPolicy.controlMirrors = [
    { kind: "length", controlId: "distance", connectionIds: ["missing"] },
  ];
  expect(() => pathControlBoard(level.given, source, badPolicy, request("ref").selection)).toThrow(
    /supported board length/u,
  );
  badPolicy.controlMirrors[0] = {
    kind: "length",
    controlId: "distance",
    connectionIds: ["lightLaserC7"],
  };
  expect(() => pathControlBoard(level.given, source, badPolicy, request("ref").selection)).toThrow(
    /supported board length/u,
  );
});

type InputProps = {
  "aria-label": string;
  value: number | string;
  min: number;
  max: number;
  step: number;
  onChange(event: { target: { value: string } }): void;
};
function inputs(node: ReactNode): InputProps[] {
  if (Array.isArray(node)) return node.flatMap(inputs);
  if (!isValidElement<{ children?: ReactNode }>(node)) return [];
  if (node.type === "input") return [node.props as unknown as InputProps];
  return inputs(node.props.children);
}
function controlEvent(label: string, raw: string) {
  let changed: PathSelection | undefined;
  const tree = PathControls({
    source,
    selection: initialPathSelection(source),
    change: (value) => {
      changed = value;
    },
    disabled: false,
  });
  const field = inputs(tree).find((row) => row["aria-label"] === label);
  if (!field) throw new Error("Missing UI input.");
  field.onChange({ target: { value: raw } });
  if (!changed) throw new Error("Missing selection change.");
  return changed;
}
test("the real input handlers expose declared units and retain blank invalid state", () => {
  const tree = PathControls({
    source,
    selection: initialPathSelection(source),
    change: () => {},
    disabled: true,
  });
  expect(tree.props.disabled).toBe(true);
  const fields = inputs(tree).filter((field) => field["aria-label"]);
  expect(fields.map(({ min, max, step, value }) => ({ min, max, step, value }))).toEqual([
    { min: 500, max: 6000, step: 10, value: 1000 },
    { min: 1, max: 1.5, step: 0.01, value: 1 },
  ]);
  expect(controlEvent("Distance (km)", "3000")).toEqual(request("ref").selection);
  expect(validPathSelection(source, controlEvent("Distance (km)", ""))).toBe(false);
  expect(validPathSelection(source, controlEvent("Fiber route factor", "1.234"))).toBe(false);
});
test("input conversion must not round a value outside the declared range into a valid value", () => {
  expect(validPathSelection(source, controlEvent("Fiber route factor", "1.5000000001"))).toBe(
    false,
  );
  expect(validPathSelection(source, controlEvent("Distance (km)", "6000.0000000001"))).toBe(false);
});

test("exact decimal UI input accepts trailing zeroes and rejects non-decimal or excessive input", () => {
  expect(controlEvent("Fiber route factor", "1.3500000000").controls[1]).toEqual({
    kind: "routeFactor",
    controlId: "fiberFactor",
    valuePpm: 1_350_000,
  });
  expect(controlEvent("Distance (km)", "3000.0000000000")).toEqual(request("ref").selection);
  for (const raw of [" ", "-1", "Infinity", "NaN", "1e0", "1.0000001", "9".repeat(129)]) {
    expect(validPathSelection(source, controlEvent("Fiber route factor", raw)), raw).toBe(false);
  }
});

/** fabric-05: the micro-batch control of a pipeline training run (reference 32, naive 4). */
const pipeline = load<LevelSpec>("levels/fabric/fabric-05.json");
if (pipeline.lab?.kind !== "path") throw new Error("Wrong fabric-05 fixture.");
const pipelineSource = pipeline.lab.source;
const pipelinePolicy = load<Record<string, PathPolicy>>("path/fabric-05/board-policies.json")[
  "fabric-05"
];
if (!pipelinePolicy) throw new Error("Missing fabric-05 policy.");
const pipelineRequest = (kind: "naive" | "ref" | "alt") =>
  load<{ board: BoardSnapshot; selection: PathSelection }>(
    `levels/fabric/fabric-05.${kind}.request.json`,
  );
const batches = (value: number): PathSelection => ({
  controls: [{ kind: "microbatches", controlId: "microbatches", value }],
});
test("the micro-batch control starts at the authored count and accepts 1 to max", () => {
  expect(initialPathSelection(pipelineSource)).toEqual(batches(4));
  expect(initialPathSelection(pipelineSource)).toEqual(pipelineRequest("naive").selection);
  for (const kind of ["ref", "alt"] as const) {
    const request = pipelineRequest(kind);
    expect(validPathSelection(pipelineSource, request.selection)).toBe(true);
    expect(
      pathControlBoard(pipeline.given, pipelineSource, pipelinePolicy, request.selection),
    ).toEqual(request.board);
  }
  expect(pipelineRequest("ref").selection).toEqual(batches(32));
  for (const value of [1, 16, 64])
    expect(validPathSelection(pipelineSource, batches(value))).toBe(true);
  for (const value of [0, -1, 65, 1.5, Number.NaN, Number.MAX_SAFE_INTEGER + 1])
    expect(validPathSelection(pipelineSource, batches(value)), String(value)).toBe(false);
  // A source with two different authored counts has no fixed start.
  const split = structuredClone(pipelineSource);
  if (split.workload.kind !== "pipeline") throw new Error("Missing pipeline workload.");
  split.workload.microbatches = 8;
  expect(() => initialPathSelection(split)).toThrow(/micro-batch/u);
});
test("the micro-batch number field sends whole numbers only", () => {
  const sent = (raw: string) => {
    let changed: PathSelection | undefined;
    const tree = PathControls({
      source: pipelineSource,
      selection: initialPathSelection(pipelineSource),
      change: (value) => {
        changed = value;
      },
      disabled: false,
    });
    const fields = inputs(tree);
    expect(fields.map(({ min, max, step, value }) => ({ min, max, step, value }))).toEqual([
      { min: 1, max: 64, step: 1, value: 4 },
      { min: 1, max: 64, step: 1, value: 4 },
    ]);
    const field = fields.find((row) => row["aria-label"] === "Micro-batches per step");
    if (!field) throw new Error("Missing micro-batch field.");
    field.onChange({ target: { value: raw } });
    return changed;
  };
  expect(sent("32")).toEqual(pipelineRequest("ref").selection);
  expect(sent("32.0")).toEqual(pipelineRequest("ref").selection);
  for (const raw of ["", "1.5", "-2", "1e1", "99"])
    expect(validPathSelection(pipelineSource, sent(raw) as PathSelection), raw).toBe(false);
});
