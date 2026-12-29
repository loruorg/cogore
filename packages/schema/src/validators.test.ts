import { readFileSync } from "node:fs";
import * as v from "valibot";
import { describe, expect, it } from "vitest";
import {
  BoardCheckpointSchema,
  BoardSnapshotSchema,
  BurnInSchema,
  EndpointSchema,
  EventSchema,
  IsolationRuleSchema,
  JobSpecSchema,
  LabSpecSchema,
  LevelSpecSchema,
  LevelTextSchema,
  PartSchema,
  PartSpecSchema,
  PlayerAnswerSchema,
  ReplicaTimingSchema,
  SagaSpecSchema,
  TimeSpecSchema,
  TrafficClassSchema,
  TuneControlsSchema,
  ZoneSchema,
} from "../generated/validators.js";

describe("Rust schema runtime validators", () => {
  it("keeps old isolation rules absent and checks fixed bounded class pairs", () => {
    const old = JSON.parse(
      readFileSync(new URL("../../content/levels/signal/signal-01.json", import.meta.url), "utf8"),
    );
    expect(
      Object.hasOwn(v.parse(LevelSpecSchema, old) as Record<string, unknown>, "isolationRules"),
    ).toBe(false);
    const rule = { classes: ["checkout", "batch"], resource: "serviceWorkerPool" };
    expect(v.parse(IsolationRuleSchema, rule)).toEqual(rule);
    for (const classes of [
      [],
      ["a"],
      ["a", "b", "c"],
      ["a", "a"],
      ["", "b"],
      ["a".repeat(65), "b"],
      ["bad.id", "b"],
      ["bad\n", "b"],
    ])
      expect(v.safeParse(IsolationRuleSchema, { ...rule, classes }).success).toBe(false);
    expect(v.safeParse(IsolationRuleSchema, { ...rule, resource: "database" }).success).toBe(false);
    expect(v.safeParse(IsolationRuleSchema, { ...rule, editable: true }).success).toBe(false);
    expect(
      v.safeParse(LevelSpecSchema, { ...old, isolationRules: Array(7).fill(rule) }).success,
    ).toBe(false);
    expect(v.safeParse(LevelSpecSchema, { ...old, isolationRules: null }).success).toBe(false);
    // Class existence and reversed-pair checks use the trusted native level validator.
  });
  it("keeps absent Tune policy absent and validates bounded control maps", () => {
    const old = JSON.parse(
      readFileSync(new URL("../../content/levels/wire/wire-02.json", import.meta.url), "utf8"),
    );
    const parsed = v.parse(LevelSpecSchema, old) as Record<string, unknown>;
    expect(Object.hasOwn(parsed, "tuneControls")).toBe(false);
    expect(Object.hasOwn(parsed, "replicationTiming")).toBe(false);
    expect(
      (v.parse(LevelSpecSchema, { ...old, tuneControls: null }) as Record<string, unknown>)
        .tuneControls,
    ).toBeNull();
    expect(v.parse(TuneControlsSchema, {})).toEqual({ parts: {}, connections: {} });
    for (const bad of [
      { parts: { "has.dot": ["replicas"] } },
      { parts: { db: [] } },
      { parts: { db: ["replicas", "replicas"] } },
      { parts: { db: Array.from({ length: 65 }, (_, i) => `prop${i}`) } },
      {
        parts: Object.fromEntries(
          Array.from({ length: 501 }, (_, i) => [`part${i}`, ["replicas"]]),
        ),
      },
      { connections: { path: ["protocol"] } },
      { connections: { path: ["tls", "tls"] } },
      { connections: { path: [] } },
      {
        connections: Object.fromEntries(
          Array.from({ length: 1501 }, (_, i) => [`path${i}`, ["tls"]]),
        ),
      },
    ])
      expect(v.safeParse(TuneControlsSchema, bad).success).toBe(false);
  });

  it("checks bounded per-replica apply delays and timing group IDs", () => {
    expect(v.safeParse(ReplicaTimingSchema, { applyDelaySeconds: [0, 0.05, 3600] }).success).toBe(
      true,
    );
    for (const values of [[], Array(101).fill(0), [-1], [Infinity], [NaN], [3601]]) {
      expect(v.safeParse(ReplicaTimingSchema, { applyDelaySeconds: values }).success).toBe(false);
    }
    const level = JSON.parse(
      readFileSync(new URL("../../content/levels/quorum/quorum-08.json", import.meta.url), "utf8"),
    );
    expect(v.safeParse(LevelSpecSchema, level).success).toBe(true);
    expect(
      v.safeParse(LevelSpecSchema, {
        ...level,
        replicationTiming: { "bad.id": { applyDelaySeconds: [0] } },
      }).success,
    ).toBe(false);
    expect(
      v.safeParse(LevelSpecSchema, {
        ...level,
        replicationTiming: Object.fromEntries(
          Array.from({ length: 501 }, (_, i) => [`part${i}`, { applyDelaySeconds: [0] }]),
        ),
      }).success,
    ).toBe(false);
  });
  it("keeps old transaction labs unchanged and checks bounded final-state rules", () => {
    const old = {
      kind: "tx",
      isolation: "snapshot",
      rows: { a: 1, b: 1 },
      transactions: [
        { id: "a", operations: [{ kind: "commit" }] },
        { id: "b", operations: [{ kind: "commit" }] },
      ],
      schedule: [],
    };
    expect(v.parse(LabSpecSchema, old)).toEqual(old);
    expect(
      v.safeParse(LabSpecSchema, {
        ...old,
        invariants: [
          { kind: "sum_at_least", rows: ["a", "b"], minimum: 1 },
          { kind: "row_count_at_most", prefix: "booking:", maximum: 1 },
        ],
      }).success,
    ).toBe(true);
    for (const invariant of [
      { kind: "sum_at_least", rows: [], minimum: 1 },
      { kind: "sum_at_least", rows: ["a", "a"], minimum: 1 },
      { kind: "sum_at_least", rows: ["a"], minimum: Number.MAX_SAFE_INTEGER + 1 },
      { kind: "row_count_at_most", prefix: "", maximum: 1 },
      { kind: "row_count_at_most", prefix: "booking:", maximum: 257 },
    ]) {
      expect(v.safeParse(LabSpecSchema, { ...old, invariants: [invariant] }).success).toBe(false);
    }
    expect(
      v.safeParse(LabSpecSchema, {
        ...old,
        invariants: Array.from({ length: 17 }, () => ({
          kind: "sum_at_least",
          rows: ["a"],
          minimum: 1,
        })),
      }).success,
    ).toBe(false);
  });
  it("uses the shared board ID cases, including final newline rejection", () => {
    const fixture = JSON.parse(
      readFileSync(new URL("../fixtures/board-ids.json", import.meta.url), "utf8"),
    ) as { cases: Array<{ id: string; valid: boolean }> };
    for (const { id, valid } of fixture.cases) {
      expect(v.safeParse(PartSchema, { id, type: "client.web" }).success, JSON.stringify(id)).toBe(
        valid,
      );
      expect(
        v.safeParse(ZoneSchema, { id, type: "zone.host", w: 100, h: 100 }).success,
        JSON.stringify(id),
      ).toBe(valid);
      expect(
        v.safeParse(EndpointSchema, { node: id, port: "in" }).success,
        JSON.stringify(id),
      ).toBe(valid);
      expect(
        v.safeParse(PartSchema, { id: "valid", type: "client.web", parent: id }).success,
        JSON.stringify(id),
      ).toBe(valid);
    }
  });
  it("keeps saga steps bounded and their compensation target optional", () => {
    expect(v.parse(SagaSpecSchema, { steps: [{ forward: "reserve" }] })).toEqual({
      steps: [{ forward: "reserve", compensate: null }],
    });
    expect(
      v.safeParse(SagaSpecSchema, {
        steps: Array.from({ length: 16 }, (_, i) => ({
          forward: `step-${i}`,
          compensate: `undo-${i}`,
        })),
      }).success,
    ).toBe(true);
    for (const steps of [
      [],
      Array.from({ length: 17 }, (_, i) => ({ forward: `step-${i}` })),
      [{ forward: 1 }],
      [{ forward: "reserve", compensate: 42 }],
    ]) {
      expect(v.safeParse(SagaSpecSchema, { steps }).success).toBe(false);
    }
  });
  it("validates additive link latency in milliseconds and expiry in seconds", () => {
    const event = { kind: "link_latency", at: 1, connection: "path", ms: 200 };
    expect(v.safeParse(EventSchema, event).success).toBe(true);
    expect(v.safeParse(EventSchema, { ...event, duration: 3 }).success).toBe(true);
    for (const invalid of [
      { ...event, ms: -1 },
      { ...event, ms: Infinity },
      { ...event, duration: 0 },
      { ...event, duration: -1 },
      { ...event, duration: Infinity },
    ]) {
      expect(v.safeParse(EventSchema, invalid).success).toBe(false);
    }
  });
  it("keeps named destinations optional, unique, and bounded", () => {
    const traffic = {
      id: "events",
      from: "users",
      rate: { base: 1 },
      reqBytes: 64,
      respBytes: 32,
      readRatio: 0,
    };
    expect(v.parse(TrafficClassSchema, traffic)).toMatchObject({ destinations: [] });
    expect(
      v.safeParse(TrafficClassSchema, {
        ...traffic,
        destinations: Array.from({ length: 500 }, (_, i) => `sink-${i}`),
      }).success,
    ).toBe(true);
    for (const destinations of [
      ["same", "same"],
      [42],
      Array.from({ length: 501 }, (_, i) => `sink-${i}`),
    ]) {
      expect(v.safeParse(TrafficClassSchema, { ...traffic, destinations }).success).toBe(false);
    }
  });
  it("keeps fixed task counts safe and duration values finite", () => {
    expect(v.parse(JobSpecSchema, {})).toEqual({
      initialCount: 0,
      durationSeconds: 0,
      poisonRatio: 0,
      delaySeconds: 0,
    });
    expect(
      v.safeParse(JobSpecSchema, { initialCount: Number.MAX_SAFE_INTEGER, poisonRatio: 1 }).success,
    ).toBe(true);
    for (const jobs of [
      { initialCount: Number.MAX_SAFE_INTEGER + 1 },
      { initialCount: -1 },
      { initialCount: 0.5 },
      { durationSeconds: -1 },
      { durationSeconds: Number.POSITIVE_INFINITY },
      { delaySeconds: -1 },
      { delaySeconds: Number.NaN },
      { poisonRatio: -0.01 },
      { poisonRatio: 1.01 },
    ])
      expect(v.safeParse(JobSpecSchema, jobs).success).toBe(false);
  });
  it("keeps shared data IDs bounded and validates a deletion fraction", () => {
    const traffic = {
      id: "reads",
      from: "users",
      rate: { base: 1 },
      reqBytes: 64,
      respBytes: 256,
      readRatio: 1,
    };
    expect(v.parse(TrafficClassSchema, traffic)).toMatchObject({ dataset: null });
    expect(v.safeParse(TrafficClassSchema, { ...traffic, dataset: "accounts-v1" }).success).toBe(
      true,
    );
    for (const dataset of ["", "A", "two words", "a--b", "x".repeat(65)]) {
      expect(v.safeParse(TrafficClassSchema, { ...traffic, dataset }).success).toBe(false);
    }
    const deletion = { kind: "delete", at: 10, part: "db", class: "reads", fraction: 0.2 };
    expect(v.safeParse(EventSchema, deletion).success).toBe(true);
    for (const fraction of [-0.1, 1.1, Number.NaN]) {
      expect(v.safeParse(EventSchema, { ...deletion, fraction }).success).toBe(false);
    }
  });
  it("validates player answers and board checkpoints without mixed payloads", () => {
    for (const answer of [
      { type: "estimate", value: 300, unit: "requests" },
      { type: "order", steps: ["dns", "tcp", "tls"] },
      { type: "choose", option: "a" },
    ])
      expect(v.safeParse(PlayerAnswerSchema, answer).success).toBe(true);
    expect(v.safeParse(PlayerAnswerSchema, { type: "choose", option: "a", value: 2 }).success).toBe(
      false,
    );
    expect(
      v.safeParse(PlayerAnswerSchema, { type: "estimate", value: Number.NaN, unit: "ms" }).success,
    ).toBe(false);
    expect(v.safeParse(BoardCheckpointSchema, { tick: 100, board: {} }).success).toBe(true);
    expect(v.safeParse(BoardCheckpointSchema, { tick: -1, board: {} }).success).toBe(false);
  });
  it("fills the same board defaults as Rust and rejects unknown fields", () => {
    const parsed = v.parse(BoardSnapshotSchema, {});
    expect(parsed).toEqual({
      schema: 1,
      catalogVersion: "1",
      priceTable: "2026-10",
      parts: [],
      connections: [],
      zones: [],
    });
    expect(v.safeParse(BoardSnapshotSchema, { secret: true }).success).toBe(false);
  });

  it("rejects a wrong nested union value and accepts the exact event fields", () => {
    expect(
      v.safeParse(EventSchema, { kind: "spike", at: 30, class: "read", factor: 3, duration: 10 })
        .success,
    ).toBe(true);
    expect(
      v.safeParse(EventSchema, { kind: "spike", at: 30, class: "read", factor: "3", duration: 10 })
        .success,
    ).toBe(false);
    expect(
      v.safeParse(EventSchema, { kind: "heal", at: 1, connection: "link", part: "api" }).success,
    ).toBe(false);
  });

  it("checks integer bounds, finite numbers, and exact tuple lengths", () => {
    expect(v.safeParse(TimeSpecSchema, { ticks: 0.5, tickSeconds: 0.1 }).success).toBe(false);
    expect(
      v.safeParse(TimeSpecSchema, { ticks: 600, tickSeconds: Number.POSITIVE_INFINITY }).success,
    ).toBe(false);
    const text = {
      title: "Run",
      brief: "Run",
      hints: ["one", "two"],
      explanation: "Run",
      concept_card: "Run",
    };
    expect(v.safeParse(LevelTextSchema, text).success).toBe(false);
    expect(v.safeParse(LevelTextSchema, { ...text, hints: ["one", "two", "three"] }).success).toBe(
      true,
    );
  });

  it("keeps all seed bits and rejects noncanonical or out-of-range seeds", () => {
    expect(v.safeParse(BurnInSchema, { seed: "18446744073709551615", events: [] }).success).toBe(
      true,
    );
    for (const seed of [42, "042", "-1", "18446744073709551616"]) {
      expect(v.safeParse(BurnInSchema, { seed, events: [] }).success).toBe(false);
    }
  });

  it("validates the real catalog and catches an invalid property union", () => {
    const file = new URL("../../content/catalog/parts/cache.redis.json", import.meta.url);
    const part: Record<string, unknown> = JSON.parse(readFileSync(file, "utf8"));
    expect(v.safeParse(PartSpecSchema, part).success).toBe(true);
    expect(
      v.safeParse(PartSpecSchema, {
        ...part,
        props: { broken: { type: "number", default: true, min: 0, max: 1, editable: true } },
      }).success,
    ).toBe(false);
  });
});
