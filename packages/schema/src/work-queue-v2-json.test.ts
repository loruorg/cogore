import { describe, expect, it } from "vitest";
import source from "../../../crates/sim/tests/fixtures/work_queue_v2/sources/s1.json";
import v1 from "../fixtures/work-queue-json.json";
import type { WorkQueueSpecV2 } from "../generated/content.js";
import { parseWorkQueueSpecJson } from "./work-queue-json.js";
import {
  parseWorkQueueSelectionV2Json,
  parseWorkQueueSourceJson,
  parseWorkQueueSpecV2Json,
  validateWorkQueueSelectionV2,
  validateWorkQueueSource,
  validateWorkQueueSpecV2,
} from "./work-queue-v2-json.js";

function required<T>(value: T | undefined): T {
  if (value === undefined) throw new Error("Missing boundary fixture row.");
  return value;
}

const fresh = () => parseWorkQueueSpecV2Json(JSON.stringify(source));
const selected = () => ({
  nodes: [
    { id: "worker", settings: { role: "worker" } },
    { id: "inbox", settings: { role: "inbox", capacityJobs: 2, maxAttempts: 3 } },
  ],
  routes: [
    {
      id: "link",
      fromActorId: "worker",
      fromPort: "reserve",
      toActorId: "inbox",
      toPort: "reserve",
      message: "directReserve",
    },
  ],
});

describe("V2 raw source and selection boundaries", () => {
  it("dispatches exact schemas and preserves the existing V1 parser", () => {
    expect(parseWorkQueueSourceJson(JSON.stringify(v1.spec))).toEqual(
      parseWorkQueueSpecJson(JSON.stringify(v1.spec)),
    );
    expect(parseWorkQueueSourceJson(JSON.stringify(source))).toEqual(fresh());
    expect(() => parseWorkQueueSpecJson(JSON.stringify(source))).toThrow();
    expect(() => parseWorkQueueSpecV2Json(JSON.stringify(v1.spec))).toThrow();
    const raw = JSON.stringify(source);
    for (const token of [
      "2.00000000000000001",
      "1.99999999999999999",
      "-0",
      "3",
      "null",
      '"2"',
      '2,"schema":2',
    ])
      expect(() =>
        parseWorkQueueSourceJson(raw.replace('"schema":2', `"schema":${token}`)),
      ).toThrow();
    expect(() => parseWorkQueueSourceJson(raw.replace('"schema":2,', ""))).toThrow();
    expect(parseWorkQueueSourceJson(raw.replace('"schema":2', '"schema":20e-1'))).toEqual(fresh());
  });

  it("rejects semantic source violations with unique closed fields", () => {
    const changes: Array<(s: WorkQueueSpecV2) => void> = [
      (s) => {
        s.bindings.queueId = s.bindings.producerId;
      },
      (s) => {
        s.bindings.queueId = "a".repeat(33);
      },
      (s) => {
        s.policy.allowedRoles = ["producer", "inbox", "timer"];
      },
      (s) => {
        s.policy.maxParts = 3;
      },
      (s) => {
        s.policy.maxAttempts = { min: 4, max: 3 };
      },
      (s) => {
        s.policy.visibilityTimeoutMs = { min: 0, max: 60 };
      },
      (s) => {
        s.defaults.inbox.capacityJobs = 9;
      },
      (s) => {
        s.defaults.inbox.maxAttempts = 1;
      },
      (s) => {
        s.defaults.dispatcher.visibilityTimeoutMs = 59;
      },
      (s) => {
        s.defaults.timer.retryDelayMs = 8;
      },
      (s) => {
        s.expected.completed = [];
      },
      (s) => {
        s.expected.deadLetters = [...s.expected.completed];
      },
      (s) => {
        s.expected.completed = ["unknown"];
      },
      (s) => {
        required(s.operations[0]).action = { kind: "enqueue", jobId: "unknown" };
      },
      (s) => {
        required(s.operations[0]).action = {
          kind: "fail",
          workerId: required(s.bindings.workerIds[0]),
          reservationId: "future",
        };
      },
      (s) => {
        required(s.operations[1]).atMs = 11;
      },
      (s) => {
        required(s.operations[3]).atMs = s.horizonMs + 1;
      },
      (s) => {
        required(s.operations[2]).action = structuredClone(required(s.operations[1]).action);
      },
      (s) => {
        required(s.operations[1]).action = {
          kind: "reserve",
          workerId: "unknown",
          reservationId: "first",
          commitDelayMs: 0,
        };
      },
    ];
    for (const change of changes) {
      const value = fresh();
      change(value);
      expect(() => validateWorkQueueSpecV2(value)).toThrow();
    }
    expect(() => validateWorkQueueSpecV2({ ...fresh(), extra: true })).toThrow();
    expect(() => validateWorkQueueSource({ ...fresh(), schema: Number.NaN })).toThrow();
  });

  it("keeps same-time source order and valid future commit or pause times", () => {
    const value = fresh();
    value.horizonMs = 600_000;
    value.operations.push({
      id: "pause",
      atMs: 600_000,
      action: {
        kind: "pauseWorker",
        workerId: required(value.bindings.workerIds[0]),
        durationMs: 60_000,
      },
    });
    expect(validateWorkQueueSpecV2(value).operations).toEqual(value.operations);
    const raw = JSON.stringify(value).replace('"durationMs":60000', '"durationMs":6e4');
    expect(parseWorkQueueSpecV2Json(raw)).toEqual(value);
    expect(() =>
      parseWorkQueueSpecV2Json(
        raw.replace('"durationMs":6e4', '"durationMs":59999.999999999999999'),
      ),
    ).toThrow();
  });

  it("checks 2 MiB, depth32, fields32, jobs256 and operations4096 before allocation", () => {
    const raw = JSON.stringify(source).padEnd(2 * 1024 * 1024, " ");
    expect(parseWorkQueueSpecV2Json(raw)).toEqual(fresh());
    expect(() => parseWorkQueueSpecV2Json(`${raw} `)).toThrow(/2 MiB/);
    expect(() => parseWorkQueueSpecV2Json(`${"[".repeat(33)}0${"]".repeat(33)}`)).toThrow(
      /nesting/,
    );
    expect(() =>
      parseWorkQueueSpecV2Json(`{${Array.from({ length: 33 }, (_, i) => `"k${i}":0`).join(",")}}`),
    ).toThrow(/fields/);
    const value = fresh();
    value.jobs = Array.from({ length: 256 }, (_, i) => `job-${i}`);
    value.expected = { completed: [...value.jobs], deadLetters: [] };
    value.operations = Array.from({ length: 4096 }, (_, i) => ({
      id: `op-${i}`,
      atMs: 0,
      action: { kind: "enqueue" as const, jobId: "job-0" },
    }));
    expect(parseWorkQueueSpecV2Json(JSON.stringify(value)).operations).toHaveLength(4096);
    value.operations.push({
      id: "one-too-many",
      atMs: 0,
      action: { kind: "enqueue", jobId: "job-0" },
    });
    expect(() => parseWorkQueueSpecV2Json(JSON.stringify(value))).toThrow();
    value.operations.pop();
    value.jobs.push("extra");
    value.expected.completed.push("extra");
    expect(() => parseWorkQueueSpecV2Json(JSON.stringify(value))).toThrow();
  });

  it("rejects numeric errors in all V2 settings and strict selection identity", () => {
    for (const bad of [-0, Number.NaN, Number.POSITIVE_INFINITY, 1.5, 2 ** 32]) {
      for (const [role, key] of [
        ["inbox", "capacityJobs"],
        ["inbox", "maxAttempts"],
        ["dispatcher", "visibilityTimeoutMs"],
        ["timer", "retryDelayMs"],
      ] as const) {
        const value = fresh();
        Object.assign(value.defaults[role], { [key]: bad });
        expect(() => validateWorkQueueSpecV2(value)).toThrow();
      }
    }
    expect(parseWorkQueueSelectionV2Json(JSON.stringify(selected()))).toEqual(selected());
    for (const change of [
      (s: ReturnType<typeof selected>) => {
        required(s.routes[0]).id = required(s.nodes[0]).id;
      },
      (s: ReturnType<typeof selected>) => {
        required(s.nodes[0]).id = "a".repeat(33);
      },
      (s: ReturnType<typeof selected>) => {
        required(s.routes[0]).id = "link\n";
      },
    ]) {
      const value = selected();
      change(value);
      expect(() => validateWorkQueueSelectionV2(value)).toThrow();
    }
    expect(() =>
      parseWorkQueueSelectionV2Json(
        JSON.stringify(selected()).replace('"capacityJobs":2', '"capacityJobs":2.0000000000000001'),
      ),
    ).toThrow();
    expect(() => parseWorkQueueSelectionV2Json('{"nodes":[],"nodes":[],"routes":[]}')).toThrow(
      /repeated/,
    );
    // Wire shape does not grant route authority. Only native graph compilation does.
    const unresolved = selected();
    required(unresolved.routes[0]).toActorId = "absent";
    expect(validateWorkQueueSelectionV2(unresolved)).toEqual(unresolved);
  });
});
