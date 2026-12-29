import * as v from "valibot";
import type { WorkQueueSelection, WorkQueueSettings, WorkQueueSpec } from "../generated/content.js";
import { WorkQueueSelectionSchema, WorkQueueSpecSchema } from "../generated/validators.js";
import { parseLabIntegerJson } from "./path-json.js";

function fail(path: string, message: string): never {
  throw new TypeError(`${path}: ${message}`);
}

function checkSettings(spec: WorkQueueSpec, settings: WorkQueueSettings): void {
  const policy = spec.policy;
  for (const key of [
    "capacityJobs",
    "visibilityTimeoutMs",
    "maxAttempts",
    "retryDelayMs",
    "activeWorkers",
  ] as const) {
    if (settings[key] < policy[key].min || settings[key] > policy[key].max)
      fail("settings", "A selected setting is outside the authored policy.");
  }
  if (
    !policy.deadLetters.includes(settings.deadLetters) ||
    !policy.reservationModes.includes(settings.reservationMode) ||
    !policy.completionModes.includes(settings.completionMode)
  )
    fail("settings", "A selected setting is outside the authored policy.");
}

/** Semantic checks match the native source decoder. This does not verify a board. */
export function validateWorkQueueSpec(input: unknown): WorkQueueSpec {
  const spec = v.parse(WorkQueueSpecSchema, input) as WorkQueueSpec;
  const { bindings, policy } = spec;
  const actors = [bindings.producerId, bindings.queueId, ...bindings.workerIds];
  if (
    new Set(actors).size !== actors.length ||
    actors.some((id) => !/^[A-Za-z0-9_-]{1,32}$(?![\s\S])/.test(id))
  )
    fail("bindings", "Each actor needs a distinct valid board part ID.");
  const ranges = [
    [policy.capacityJobs, 1, 256],
    [policy.visibilityTimeoutMs, 1, 60_000],
    [policy.maxAttempts, 1, 16],
    [policy.retryDelayMs, 0, 60_000],
    [policy.activeWorkers, 1, bindings.workerIds.length],
  ] as const;
  if (
    ranges.some(([range, min, max]) => range.min < min || range.min > range.max || range.max > max)
  )
    fail("policy", "The allowed settings are outside their bounds.");
  checkSettings(spec, spec.defaults);
  const jobs = new Set(spec.jobs);
  const expected = new Set<string>();
  for (const id of [...spec.expected.completed, ...spec.expected.deadLetters]) {
    if (!jobs.has(id) || expected.has(id))
      fail("expected", "Expected jobs must be declared once in only one terminal state.");
    expected.add(id);
  }
  const calls = new Set<string>();
  let previousTime = 0;
  for (const [index, operation] of spec.operations.entries()) {
    const path = `operations[${index}]`;
    if (operation.atMs < previousTime || operation.atMs > spec.horizonMs)
      fail(path, "Operations must stay in time order within the fixed horizon.");
    previousTime = operation.atMs;
    const action = operation.action;
    if (action.kind === "enqueue") {
      if (!jobs.has(action.jobId)) fail(path, "The job is not declared.");
      continue;
    }
    if (!bindings.workerIds.includes(action.workerId)) fail(path, "The worker is not declared.");
    if (action.kind === "reserve") {
      if (calls.has(action.reservationId)) fail(path, "The reservation ID is repeated.");
      calls.add(action.reservationId);
    } else if (action.kind === "complete" || action.kind === "fail") {
      if (!calls.has(action.reservationId))
        fail(path, "The callback must name an earlier reservation call.");
    }
    // Future commit and pause times fit 660000ms under the typed bounds.
    // They stay in the future; the source horizon does not change.
  }
  return spec;
}

/** Run before JSON.parse can discard repeated fields or round numeric tokens. */
export function parseWorkQueueSpecJson(input: string): WorkQueueSpec {
  return validateWorkQueueSpec(parseLabIntegerJson(input, 4096));
}

export function parseWorkQueueSelectionJson(input: string): WorkQueueSelection {
  return v.parse(WorkQueueSelectionSchema, parseLabIntegerJson(input, 4096)) as WorkQueueSelection;
}

/** Return only settings. The caller must obtain source from the trusted stage. */
export function selectWorkQueueSettings(input: unknown, selection: unknown): WorkQueueSettings {
  const spec = validateWorkQueueSpec(input);
  const checked = v.parse(WorkQueueSelectionSchema, selection) as WorkQueueSelection;
  checkSettings(spec, checked.settings);
  return { ...checked.settings };
}
