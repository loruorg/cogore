import * as v from "valibot";
import type {
  WorkQueueNodeSettingsV2,
  WorkQueueSelectionV2,
  WorkQueueSpec,
  WorkQueueSpecV2,
} from "../generated/content.js";
import { WorkQueueSelectionV2Schema, WorkQueueSpecV2Schema } from "../generated/validators.js";
import { parseLabIntegerJson } from "./path-json.js";
import { validateWorkQueueSpec } from "./work-queue-json.js";

function fail(path: string, message: string): never {
  throw new TypeError(`${path}: ${message}`);
}
const boardId = (id: string) => /^[A-Za-z0-9_-]{1,32}$(?![\s\S])/.test(id);

function settings(spec: WorkQueueSpecV2, selected: WorkQueueNodeSettingsV2): void {
  const within = (
    key: "capacityJobs" | "maxAttempts" | "visibilityTimeoutMs" | "retryDelayMs",
    value: number,
  ) => {
    const range = spec.policy[key];
    if (value < range.min || value > range.max)
      fail("defaults", "A setting is outside the authored policy.");
  };
  if (selected.role === "inbox") {
    within("capacityJobs", selected.capacityJobs);
    within("maxAttempts", selected.maxAttempts);
  } else if (selected.role === "dispatcher") {
    within("visibilityTimeoutMs", selected.visibilityTimeoutMs);
  } else if (selected.role === "timer") {
    within("retryDelayMs", selected.retryDelayMs);
  }
}

/** Match native source semantics. This does not verify a board or grant source authority.
 * Parsed objects cannot recover duplicate fields or numeric tokens rounded by JSON.parse.
 */
export function validateWorkQueueSpecV2(input: unknown): WorkQueueSpecV2 {
  const spec = v.parse(WorkQueueSpecV2Schema, input) as WorkQueueSpecV2;
  const { bindings, policy } = spec;
  const actors = [bindings.producerId, bindings.queueId, ...bindings.workerIds];
  if (new Set(actors).size !== actors.length || actors.some((id) => !boardId(id)))
    fail("bindings", "Use distinct valid board actor IDs.");
  if (
    !(["producer", "worker", "inbox"] as const).every((role) =>
      policy.allowedRoles.includes(role),
    ) ||
    policy.maxParts < actors.length
  )
    fail("policy", "The policy must permit all protected actors.");
  for (const [range, min, max] of [
    [policy.capacityJobs, 1, 256],
    [policy.maxAttempts, 1, 16],
    [policy.visibilityTimeoutMs, 1, 60_000],
    [policy.retryDelayMs, 0, 60_000],
  ] as const) {
    if (range.min < min || range.max > max || range.min > range.max)
      fail("policy", "The range is outside its bound.");
  }
  settings(spec, { role: "inbox", ...spec.defaults.inbox });
  settings(spec, { role: "dispatcher", ...spec.defaults.dispatcher });
  settings(spec, { role: "timer", ...spec.defaults.timer });
  const jobs = new Set(spec.jobs),
    expected = new Set<string>();
  for (const job of [...spec.expected.completed, ...spec.expected.deadLetters]) {
    if (!jobs.has(job) || expected.has(job))
      fail("expected", "Each job needs exactly one expected terminal state.");
    expected.add(job);
  }
  if (expected.size !== jobs.size)
    fail("expected", "Expected terminal sets must cover all source jobs.");
  const calls = new Set<string>();
  let previous = 0;
  for (const [index, operation] of spec.operations.entries()) {
    const path = `operations[${index}]`;
    if (operation.atMs < previous || operation.atMs > spec.horizonMs)
      fail(path, "Operations must stay in time order within the horizon.");
    previous = operation.atMs;
    const action = operation.action;
    if (action.kind === "enqueue") {
      if (!jobs.has(action.jobId)) fail(path, "The job is not declared.");
    } else {
      if (!bindings.workerIds.includes(action.workerId)) fail(path, "The worker is not declared.");
      if (action.kind === "reserve") {
        if (calls.has(action.reservationId))
          fail(path, "Each reservation call needs a distinct ID.");
        calls.add(action.reservationId);
      } else if (action.kind === "complete" || action.kind === "fail") {
        if (!calls.has(action.reservationId))
          fail(path, "A callback must name an earlier reservation call.");
      }
    }
  }
  return spec;
}

/** Run on original text before JSON.parse loses token evidence. */
export function parseWorkQueueSpecV2Json(input: string): WorkQueueSpecV2 {
  return validateWorkQueueSpecV2(parseLabIntegerJson(input, 4096));
}

/** Closed wire shape only. Native compilation owns routes, catalog, source and edit policy. */
export function validateWorkQueueSelectionV2(input: unknown): WorkQueueSelectionV2 {
  const selected = v.parse(WorkQueueSelectionV2Schema, input) as WorkQueueSelectionV2;
  const ids = [
    ...selected.nodes.map((node) => node.id),
    ...selected.routes.map((route) => route.id),
  ];
  if (new Set(ids).size !== ids.length || ids.some((id) => !boardId(id)))
    fail("selection", "Use distinct valid part and link IDs.");
  return selected;
}

export function parseWorkQueueSelectionV2Json(input: string): WorkQueueSelectionV2 {
  return validateWorkQueueSelectionV2(parseLabIntegerJson(input, 4096));
}

/** This typed check cannot recover repeated fields or rounded source tokens. */
export function validateWorkQueueSource(input: unknown): WorkQueueSpec | WorkQueueSpecV2 {
  if (!input || typeof input !== "object" || Array.isArray(input))
    fail("source", "A queue source must be an object.");
  const schema = (input as { schema?: unknown }).schema;
  if (schema === 1) return validateWorkQueueSpec(input);
  if (schema === 2) return validateWorkQueueSpecV2(input);
  return fail("schema", "The queue source schema must be 1 or 2.");
}

/** Check raw tokens before schema dispatch. Never fall back to another source schema. */
export function parseWorkQueueSourceJson(input: string): WorkQueueSpec | WorkQueueSpecV2 {
  return validateWorkQueueSource(parseLabIntegerJson(input, 4096));
}
