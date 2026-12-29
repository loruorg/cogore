import * as v from "valibot";
import { describe, expect, it } from "vitest";
import source from "../../../crates/sim/tests/fixtures/work_queue_v2/sources/s1.json";
import v1Source from "../fixtures/work-queue-json.json";
import {
  LabSpecSchema,
  WorkQueueAnyViewSchema,
  WorkQueueCommandV2Schema,
  WorkQueueViewSchema,
  WorkQueueViewV2Schema,
  WorkQueueWitnessV2Schema,
} from "../generated/validators.js";

function required<T>(value: T | undefined): T {
  if (value === undefined) throw new Error("Missing boundary fixture row.");
  return value;
}

// These are wire-shape probes. They do not claim native execution or passing jobs.
function view1() {
  return {
    inputHash: "a".repeat(64),
    result: {
      modelVersion: "work-queue/1",
      status: "ready",
      pass: false,
      timeMs: 0,
      cursor: 0,
      settings: v1Source.spec.defaults,
      metrics: {
        enqueued: 0,
        reservations: 0,
        completed: 0,
        failures: 0,
        expirations: 0,
        retriesReady: 0,
        deadLetters: 0,
        lost: 0,
      },
      jobs: [{ id: "job", attempts: 0, acceptedOrder: null, state: { kind: "notEnqueued" } }],
      calls: [],
      workers: [{ id: "worker", active: true, pausedUntilMs: 0 }],
      pendingEvents: [],
      trace: [],
    },
  };
}
function view2() {
  const receipt = {
    jobId: "job",
    workerId: "worker",
    issuerId: "dispatcher",
    authorityId: "store",
    attempt: 1,
    generation: 1,
    deadlineMs: 60,
  };
  const closure = { receipt, reason: "failed" };
  return {
    inputHash: "b".repeat(64),
    result: {
      modelVersion: "work-queue/2",
      timeMs: 0,
      cursor: 1,
      stop: "running",
      passed: false,
      processingAttempts: 1,
      completed: [],
      deadLetters: [],
      witnesses: ["unrouted"],
      nodes: [
        {
          actorId: "store",
          role: "store",
          readyJobs: [],
          capacityJobs: [],
          rows: [{ jobId: "job", state: "retryWait", attempts: 1, generation: 1, receipt }],
          directReceipts: [],
          retained: [closure],
          timers: [{ closure, dueMs: 10, emitted: false }],
          pausedUntilMs: null,
        },
      ],
      trace: [
        {
          timeMs: 0,
          causalRound: 0,
          phase: 0,
          sequence: 0,
          actorId: "store",
          edgeId: null,
          reply: false,
          command: "close",
          jobId: "job",
          reservationId: "call",
          before: null,
          after: null,
          outcome: "failed",
          witnesses: ["unrouted"],
        },
      ],
    },
  };
}

describe("generated closed queue unions", () => {
  it("keeps schema1 and schema2 source branches separate under one workQueue tag", () => {
    for (const spec of [v1Source.spec, source])
      expect(v.parse(LabSpecSchema, { kind: "workQueue", source: spec })).toEqual({
        kind: "workQueue",
        source: spec,
      });
    for (const spec of [
      { ...source, schema: 1 },
      { ...v1Source.spec, schema: 2 },
      { ...source, schema: 3 },
      { ...source, extra: true },
    ])
      expect(v.safeParse(LabSpecSchema, { kind: "workQueue", source: spec }).success).toBe(false);
    const legacy = {
      kind: "tx",
      isolation: "serializable",
      rows: {},
      transactions: [],
      schedule: [],
    };
    expect(v.parse(LabSpecSchema, legacy)).toEqual(legacy);
  });

  it("accepts each closed view only with its exact modelVersion", () => {
    expect(v.parse(WorkQueueAnyViewSchema, view1())).toEqual(view1());
    expect(v.parse(WorkQueueAnyViewSchema, view2())).toEqual(view2());
    expect(v.safeParse(WorkQueueViewSchema, view2()).success).toBe(false);
    expect(v.safeParse(WorkQueueViewV2Schema, view1()).success).toBe(false);
    for (const version of ["work-queue/1", "work-queue/3", ""]) {
      const value = view2();
      value.result.modelVersion = version;
      expect(v.safeParse(WorkQueueAnyViewSchema, value).success).toBe(false);
    }
    expect(v.safeParse(WorkQueueAnyViewSchema, { ...view2(), state: {} }).success).toBe(false);
    expect(
      v.safeParse(WorkQueueAnyViewSchema, { ...view2(), result: { ...view2().result, pass: true } })
        .success,
    ).toBe(false);
  });

  it("exports exactly the six native witnesses and closed command names", () => {
    for (const witness of [
      "overlap",
      "terminalReopened",
      "staleWrite",
      "conflict",
      "unrouted",
      "capacityLeak",
    ])
      expect(v.parse(WorkQueueWitnessV2Schema, witness)).toBe(witness);
    for (const witness of [
      "lostJob",
      "exhaustedPendingRetention",
      "expectedOutcome",
      "unrouted.extra",
    ])
      expect(v.safeParse(WorkQueueWitnessV2Schema, witness).success).toBe(false);
    for (const command of [
      "prepare",
      "finalize",
      "cancel",
      "close",
      "released",
      "retained",
      "sourceCallback",
    ])
      expect(v.parse(WorkQueueCommandV2Schema, command)).toBe(command);
    for (const command of ["execute", "restore", "fail", "completeNow", "__proto__"])
      expect(v.safeParse(WorkQueueCommandV2Schema, command).success).toBe(false);
  });

  it("requires the full authority-aware closure and valid numeric receipt", () => {
    for (const key of [
      "jobId",
      "workerId",
      "issuerId",
      "authorityId",
      "attempt",
      "generation",
      "deadlineMs",
    ]) {
      const value = view2();
      Reflect.deleteProperty(required(required(value.result.nodes[0]).retained[0]).receipt, key);
      expect(v.safeParse(WorkQueueViewV2Schema, value).success).toBe(false);
    }
    for (const bad of [-0, 0, 1.5, Number.NaN, Number.POSITIVE_INFINITY, 2 ** 32]) {
      const value = view2();
      required(required(value.result.nodes[0]).timers[0]).closure.receipt.generation = bad;
      expect(v.safeParse(WorkQueueViewV2Schema, value).success).toBe(false);
    }
    for (const reason of ["completed", "failedAgain", ""]) {
      const value = view2();
      required(required(value.result.nodes[0]).retained[0]).reason = reason;
      expect(v.safeParse(WorkQueueViewV2Schema, value).success).toBe(false);
    }
    const value = view2();
    Object.assign(required(required(value.result.nodes[0]).retained[0]), { extra: true });
    expect(v.safeParse(WorkQueueViewV2Schema, value).success).toBe(false);
  });

  it("enforces nested collection and event limits", () => {
    const value = view2(),
      node = required(value.result.nodes[0]),
      event = required(value.result.trace[0]);
    for (const count of [8192, 8193]) {
      const probe = { ...value, result: { ...value.result, trace: Array(count).fill(event) } };
      expect(v.safeParse(WorkQueueViewV2Schema, probe).success).toBe(count === 8192);
    }
    for (const [key, max] of [
      ["nodes", 24],
      ["completed", 256],
      ["witnesses", 6],
    ] as const) {
      const item = key === "nodes" ? node : key === "completed" ? "job" : "unrouted";
      const probe = { ...value, result: { ...value.result, [key]: Array(max + 1).fill(item) } };
      expect(v.safeParse(WorkQueueViewV2Schema, probe).success).toBe(false);
    }
    for (const [key, max] of [
      ["rows", 256],
      ["timers", 256],
      ["retained", 256],
      ["directReceipts", 4096],
    ] as const) {
      const item =
        key === "rows"
          ? node.rows[0]
          : key === "timers"
            ? node.timers[0]
            : key === "retained"
              ? node.retained[0]
              : required(node.rows[0]).receipt;
      const probe = {
        ...value,
        result: { ...value.result, nodes: [{ ...node, [key]: Array(max + 1).fill(item) }] },
      };
      expect(v.safeParse(WorkQueueViewV2Schema, probe).success).toBe(false);
    }
    for (const [key, bad] of [
      ["timeMs", 600001],
      ["causalRound", 33],
      ["phase", 4],
      ["sequence", 8192],
    ] as const) {
      const probe = { ...value, result: { ...value.result, trace: [{ ...event, [key]: bad }] } };
      expect(v.safeParse(WorkQueueViewV2Schema, probe).success).toBe(false);
    }
  });
});
