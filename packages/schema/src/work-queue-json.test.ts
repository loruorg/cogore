import { describe, expect, it } from "vitest";
import corpus from "../fixtures/work-queue-json.json";
import type { WorkQueueSpec } from "../generated/content.js";
import { parsePathSelectionJson } from "./path-json.js";
import {
  parseWorkQueueSelectionJson,
  parseWorkQueueSpecJson,
  selectWorkQueueSettings,
  validateWorkQueueSpec,
} from "./work-queue-json.js";

describe("work queue source and selection", () => {
  it("rejects negative zero at each otherwise valid zero boundary", () => {
    const row = corpus.cases.find((item) => item.name === "all permitted zero boundaries");
    if (!row) throw new Error("Missing zero boundary fixture.");
    const zero = parseWorkQueueSpecJson(row.raw);
    expect(validateWorkQueueSpec(zero)).toEqual(zero);
    const changes: Array<(value: WorkQueueSpec) => void> = [
      (value) => {
        value.horizonMs = -0;
      },
      (value) => {
        const operation = value.operations[0];
        if (operation) operation.atMs = -0;
      },
      (value) => {
        const operation = value.operations.find((item) => item.action.kind === "reserve");
        if (operation?.action.kind === "reserve") operation.action.commitDelayMs = -0;
      },
      (value) => {
        value.defaults.retryDelayMs = -0;
      },
      (value) => {
        value.policy.retryDelayMs.min = -0;
      },
      (value) => {
        value.policy.retryDelayMs.max = -0;
      },
    ];
    for (const change of changes) {
      const value = structuredClone(zero);
      change(value);
      expect(() => validateWorkQueueSpec(value)).toThrow(/Negative zero/);
    }
  });
  it("matches every native raw case", () => {
    for (const row of corpus.cases) {
      const parse = row.target === "spec" ? parseWorkQueueSpecJson : parseWorkQueueSelectionJson;
      if (row.valid) expect(parse(row.raw), row.name).toEqual(row.expected);
      else expect(() => parse(row.raw), row.name).toThrow();
    }
  });

  it("keeps the full trusted source fixed when settings change", () => {
    const spec = parseWorkQueueSpecJson(JSON.stringify(corpus.spec));
    const before = structuredClone(spec);
    const selected = {
      settings: { ...spec.defaults, activeWorkers: 1, capacityJobs: 1, retryDelayMs: 0 },
    };
    const settings = selectWorkQueueSettings(spec, selected);
    expect(settings).toEqual(selected.settings);
    settings.capacityJobs = 2;
    expect(spec).toEqual(before);
    expect(selected.settings.capacityJobs).toBe(1);
  });

  it("checks selected values against every authored range and mode", () => {
    const base = parseWorkQueueSpecJson(JSON.stringify(corpus.spec));
    for (const key of [
      "capacityJobs",
      "visibilityTimeoutMs",
      "maxAttempts",
      "retryDelayMs",
      "activeWorkers",
    ] as const) {
      const spec = structuredClone(base);
      const value = spec.defaults[key];
      spec.policy[key] = { min: value, max: value };
      expect(selectWorkQueueSettings(spec, { settings: spec.defaults })).toEqual(spec.defaults);
      expect(() =>
        selectWorkQueueSettings(spec, { settings: { ...spec.defaults, [key]: value - 1 } }),
      ).toThrow();
    }
    const spec = structuredClone(base);
    spec.policy.deadLetters = [true];
    spec.policy.reservationModes = ["compareAndSet"];
    spec.policy.completionModes = ["receipt"];
    for (const change of [
      { deadLetters: false },
      { reservationMode: "readThenWrite" },
      { completionMode: "jobId" },
    ])
      expect(() =>
        selectWorkQueueSettings(spec, { settings: { ...spec.defaults, ...change } }),
      ).toThrow();
  });

  it("accepts4096 ordered operations without raising the Path array bound", () => {
    const spec = structuredClone(corpus.spec);
    const first = spec.operations[0];
    if (!first) throw new Error("Missing fixture operation.");
    spec.operations = Array.from({ length: 4096 }, (_, i) => ({ ...first, id: `op-${i}` }));
    expect(parseWorkQueueSpecJson(JSON.stringify(spec)).operations).toHaveLength(4096);
    spec.operations.push({ ...first, id: "extra" });
    expect(() => parseWorkQueueSpecJson(JSON.stringify(spec))).toThrow();
    expect(() => parsePathSelectionJson(JSON.stringify({ controls: Array(257).fill(0) }))).toThrow(
      /array items/,
    );
  });

  it("checks bytes, depth and duplicate fields before typed input", () => {
    const raw = JSON.stringify(corpus.spec).padEnd(2 * 1024 * 1024, " ");
    expect(parseWorkQueueSpecJson(raw)).toEqual(corpus.spec);
    expect(() => parseWorkQueueSpecJson(`${raw} `)).toThrow(/2 MiB/);
    expect(() => parseWorkQueueSpecJson(`${"[".repeat(33)}0${"]".repeat(33)}`)).toThrow(/nesting/);
    const fields = Array.from({ length: 33 }, (_, i) => `"k${i}":0`).join(",");
    expect(() => parseWorkQueueSpecJson(`{${fields}}`)).toThrow(/fields/);
    expect(() => parseWorkQueueSelectionJson('{"settings":{},"settings":{}}')).toThrow(/repeated/);
  });

  it("checks parsed objects and Rust-equivalent boundary values", () => {
    for (const key of ["schema", "horizonMs"] as const) {
      const value = structuredClone(corpus.spec);
      value[key] = -0;
      expect(() => validateWorkQueueSpec(value)).toThrow();
    }
    const spec = parseWorkQueueSpecJson(JSON.stringify(corpus.spec));
    for (const key of [
      "capacityJobs",
      "visibilityTimeoutMs",
      "maxAttempts",
      "retryDelayMs",
      "activeWorkers",
    ] as const) {
      expect(() =>
        selectWorkQueueSettings(spec, { settings: { ...spec.defaults, [key]: -0 } }),
      ).toThrow();
      expect(() =>
        selectWorkQueueSettings(spec, { settings: { ...spec.defaults, [key]: Number.NaN } }),
      ).toThrow();
    }
  });

  it("retains callback ordering and future commits and pauses", () => {
    const spec = structuredClone(corpus.spec);
    const call = spec.operations[1];
    const callback = spec.operations[2];
    if (!call || !callback) throw new Error("Missing fixture calls.");
    callback.atMs = call.atMs;
    expect(parseWorkQueueSpecJson(JSON.stringify(spec)).operations).toEqual(spec.operations);
    const parsed = parseWorkQueueSpecJson(JSON.stringify(spec));
    parsed.horizonMs = 600_000;
    parsed.operations.push({
      id: "pause",
      atMs: 600_000,
      action: { kind: "pauseWorker", workerId: "w0", durationMs: 60_000 },
    });
    expect(validateWorkQueueSpec(parsed)).toEqual(parsed);
  });
});
