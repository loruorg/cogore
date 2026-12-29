import { readFileSync } from "node:fs";
import type { SimOutputSummary } from "@cogore/schema";
import { expect, test } from "vitest";
import { bucketKey, causeKey, limitKey, uniqueKeys } from "./report-keys";

type Step = SimOutputSummary["postmortem"][number];
const step = (fields: Partial<Step>): Step => ({
  tick: 0,
  partId: null,
  connectionId: null,
  metric: "blockRate",
  value: 0,
  threshold: 0.9,
  textKey: "sim.cause.target",
  params: {},
  ...fields,
});

test("a target miss and its cause at the same tick get different keys", () => {
  // lock-08: the bot block rate misses its target, and the same step names its cause.
  const steps = [step({}), step({ textKey: "sim.cause.blockRate" }), step({})];
  const keys = uniqueKeys(steps, causeKey);
  expect(new Set(keys).size).toBe(steps.length);
  expect(keys[0]).not.toBe(keys[1]);
  // Keys stay the same for the same list, so React keeps each row.
  expect(uniqueKeys(steps, causeKey)).toEqual(keys);
});

test("repeated limits and equal histogram buckets get different keys", () => {
  const limit = {
    kind: "budget",
    textKey: "sim.limit.budget",
    pass: false,
    measured: 1,
    maximum: 0,
    partIds: [],
  } as unknown as Parameters<typeof limitKey>[0];
  expect(new Set(uniqueKeys([limit, limit], limitKey)).size).toBe(2);
  const buckets = [
    { lower: 0, upper: 0, count: 3 },
    { lower: 0, upper: 0, count: 1 },
    { lower: 0, upper: 1, count: 2 },
  ];
  expect(new Set(uniqueKeys(buckets, bucketKey)).size).toBe(3);
});

test("the report lists use these keys", () => {
  for (const file of [
    "apps/web/src/features/play/Report.tsx",
    "apps/web/src/features/play/Histograms.tsx",
    "apps/web/src/features/challenges/StageFlow.tsx",
  ]) {
    const source = readFileSync(file, "utf8");
    expect(source, file).not.toMatch(/key=\{`\$\{step\.tick\}/u);
    expect(source, file).not.toMatch(/key=\{`\$\{limit\.kind\}/u);
    expect(source, file).not.toMatch(/key=\{`\$\{bucket\.lower\}/u);
  }
});
