import { readFileSync } from "node:fs";
import {
  type BoardSnapshot,
  BoardSnapshotSchema,
  type BuiltChallenge,
  type ChallengeSpec,
  ChallengeSpecSchema,
  type LevelSpec,
  type PriceTable,
  type SimOutputSummary,
  type TestReport,
  type WorkQueueView,
} from "@cogore/schema";
import type { WorkQueueReply } from "@cogore/sim/api";
import * as v from "valibot";
import { expect, it, vi } from "vitest";
import { beginBurnIn, type ChallengeProgress, finishBurnIn } from "./progress";
import { type RestoreSimulator, recheckProgress } from "./restore";

const source = JSON.parse(
  readFileSync(
    new URL(
      "../../../../../crates/cli/tests/fixtures/work-queue-v1/challenges/work-queue.json",
      import.meta.url,
    ),
    "utf8",
  ),
);
const reference = v.parse(
  BoardSnapshotSchema,
  JSON.parse(
    readFileSync(
      new URL(
        "../../../../../crates/cli/tests/fixtures/work-queue-v1/challenges/work-queue.ref.json",
        import.meta.url,
      ),
      "utf8",
    ),
  ),
) as BoardSnapshot;
const hash = (index: number) => (index + 1).toString(16).repeat(64);

function required<T>(value: T | null | undefined): T {
  if (value === null || value === undefined) throw new Error("Missing test fixture.");
  return value;
}

function reversed<T extends object>(value: T): T {
  return Object.fromEntries(Object.entries(value).reverse()) as T;
}

function report(index: number, pass = true): TestReport {
  return {
    simVersion: source.stages[0].level.simVersion,
    pass,
    targets: [
      {
        metric: "dataMismatches",
        class: null,
        measured: pass ? 0 : 1,
        min: null,
        max: 0,
        pass,
        firstFailedTick: pass ? null : 0,
      },
    ],
    limits: [],
    costUsdMonth: 50 + index,
    invoice: [],
    p50Ms: 0,
    p99Ms: 0,
    parts: reference.parts.length,
    availability: 1,
    correctness: {
      lostWrites: 0,
      staleReads: 0,
      readYourWritesViolations: 0,
      duplicates: 0,
      doubleSpends: 0,
      doubleBookings: 0,
      outOfOrder: 0,
      lateEventsDropped: 0,
      splitBrainWrites: 0,
    },
    classes: [],
    edits: null,
    stars: pass ? 3 : 0,
    compositeScore: pass ? 100 : 0,
    bottleneck: null,
    ticksCompleted: 1,
  };
}

function fixture(count = 2) {
  const spec = v.parse(ChallengeSpecSchema, structuredClone(source)) as ChallengeSpec;
  const challenge: BuiltChallenge = {
    spec,
    stages: Object.fromEntries(
      spec.stages.map((stage, index) => [
        stage.id,
        {
          spec: stage.level,
          par: { costUsdMonth: 50 + index, p99Ms: 0, parts: reference.parts.length },
          boards: {},
        },
      ]),
    ),
  };
  const prices = {
    [required(spec.stages[0]).level.priceTable]: {
      version: required(spec.stages[0]).level.priceTable,
    } as PriceTable,
  };
  const progress: ChallengeProgress = {
    schema: 1,
    challengeId: spec.id,
    contentVersion: "current-content",
    simVersion: required(spec.stages[0]).level.simVersion,
    attemptId: "00000000-0000-4000-8000-000000000001",
    revision: count,
    stages: spec.stages.slice(0, count).map((stage, index) => ({
      stageId: stage.id,
      board: structuredClone(reference),
      report: report(index),
      inputHash: hash(index),
      hintTier: index % 4,
    })),
    burnIn: null,
  };
  return { challenge, prices, progress };
}

function worker(challenge: BuiltChallenge, failedBurnIn = false) {
  let level: LevelSpec | undefined;
  let epoch = 0;
  let index = 0;
  const calls: string[] = [];
  const result = (): WorkQueueReply => {
    const lab = level?.lab;
    if (lab?.kind !== "workQueue" || !("capacityJobs" in lab.source.defaults))
      throw new Error("Wrong V1 fixture lab.");
    const view: WorkQueueView = {
      inputHash: hash(index),
      result: {
        modelVersion: "work-queue/1",
        status: "exhausted",
        pass: index !== 6 || !failedBurnIn,
        timeMs: 10,
        cursor: 1,
        settings: lab.source.defaults,
        metrics: {
          enqueued: 1,
          reservations: 1,
          completed: 1,
          failures: 0,
          expirations: 0,
          retriesReady: 0,
          deadLetters: 0,
          lost: 0,
        },
        jobs: [],
        calls: [],
        workers: [],
        pendingEvents: [],
        trace: [],
      },
    };
    return { epoch, view };
  };
  const api = {
    load: vi.fn(async (next: LevelSpec, _prices: PriceTable, _catalog: string) => {
      calls.push("load");
      level = next;
      index =
        next.seed === challenge.spec.burnIn.seed
          ? 6
          : challenge.spec.stages.findIndex((stage) => stage.level.id === next.id);
      if (index < 0) throw new Error("Wrong fixture stage.");
    }),
    setBoard: vi.fn(async (board: BoardSnapshot) => {
      calls.push("setBoard");
      return {
        valid: board.parts.length === reference.parts.length,
        costUsdMonth: 50,
        limits: [],
        issues: [],
      };
    }),
    run: vi.fn(async () => {
      calls.push("run");
      const output: SimOutputSummary = {
        report: report(index, index !== 6 || !failedBurnIn),
        timeline: {
          tickSeconds: 0.001,
          partIds: [],
          connectionIds: [],
          classIds: [],
          completedTicks: 1,
          frameCount: 0,
        },
        finalFrame: null,
        postmortem: [],
        hash: Array(32).fill(0) as SimOutputSummary["hash"],
      };
      return output;
    }),
    queueStart: vi.fn(async () => {
      calls.push("queueStart");
      epoch++;
      return result();
    }),
    queueFinish: vi.fn(async (requested: number) => {
      calls.push("queueFinish");
      expect(requested).toBe(epoch);
      return result();
    }),
  };
  const instance: RestoreSimulator = {
    api,
    dispose: vi.fn(() => {
      calls.push("dispose");
    }),
  };
  const factory = vi.fn(() => instance);
  return { api, instance, factory, calls };
}

it("checks the saved chain with exact levels, boards, par and hint tiers, then disposes", async () => {
  const f = fixture(6),
    w = worker(f.challenge);
  await recheckProgress(f.progress, f.challenge, f.prices, w.factory);
  expect(w.factory).toHaveBeenCalledTimes(1);
  expect(w.calls).toEqual([
    ...Array.from({ length: 6 }, () => [
      "load",
      "setBoard",
      "run",
      "queueStart",
      "queueFinish",
    ]).flat(),
    "dispose",
  ]);
  for (const [index, saved] of f.progress.stages.entries()) {
    const built = required(f.challenge.stages[saved.stageId]);
    expect(w.api.load).toHaveBeenNthCalledWith(
      index + 1,
      built.spec,
      f.prices[built.spec.priceTable],
      built.spec.given.catalogVersion,
    );
    expect(w.api.setBoard).toHaveBeenNthCalledWith(index + 1, saved.board);
    const options = { par: built.par, hintTier: saved.hintTier, timeline: false, visual: false };
    expect(w.api.run).toHaveBeenNthCalledWith(index + 1, options);
    expect(w.api.queueStart).toHaveBeenNthCalledWith(index + 1, options);
  }
});

it("does not start a worker for an empty attempt", async () => {
  const f = fixture(0),
    w = worker(f.challenge);
  await recheckProgress(f.progress, f.challenge, f.prices, w.factory);
  expect(w.factory).not.toHaveBeenCalled();
});

it("rejects an empty saved board before running and disposes", async () => {
  const f = fixture(),
    w = worker(f.challenge);
  required(f.progress.stages[0]).board = v.parse(BoardSnapshotSchema, {}) as BoardSnapshot;
  await expect(recheckProgress(f.progress, f.challenge, f.prices, w.factory)).rejects.toThrow(
    "challenge.invalidProgress",
  );
  expect(w.api.run).not.toHaveBeenCalled();
  expect(w.instance.dispose).toHaveBeenCalledTimes(1);
});

it.each(["stars", "metric", "source hash", "queue pass", "epoch"])(
  "rejects changed %s evidence",
  async (kind) => {
    const f = fixture(),
      w = worker(f.challenge);
    if (kind === "stars") required(f.progress.stages[0]).report.stars = 2;
    if (kind === "metric") required(f.progress.stages[0]).report.costUsdMonth++;
    if (kind === "source hash") required(f.progress.stages[0]).inputHash = "a".repeat(64);
    if (kind === "queue pass" || kind === "epoch") {
      const finish = required(w.api.queueFinish.getMockImplementation());
      w.api.queueFinish.mockImplementation(async (requested) => {
        const value = await finish(requested);
        if (kind === "queue pass") {
          if (value.view.result.modelVersion !== "work-queue/1")
            throw new Error("Wrong V1 fixture result.");
          value.view.result.pass = false;
        } else value.epoch++;
        return value;
      });
    }
    await expect(recheckProgress(f.progress, f.challenge, f.prices, w.factory)).rejects.toThrow(
      "challenge.invalidProgress",
    );
    expect(w.instance.dispose).toHaveBeenCalledTimes(1);
    expect(w.api.load).toHaveBeenCalledTimes(1);
  },
);

it("normalizes report object order without changing stored bytes", async () => {
  const f = fixture(),
    w = worker(f.challenge);
  const saved = required(f.progress.stages[0]).report;
  const reordered = reversed(saved);
  reordered.correctness = reversed(saved.correctness);
  reordered.targets = saved.targets.map(reversed);
  required(f.progress.stages[0]).report = reordered;
  const bytes = JSON.stringify(f.progress);
  await recheckProgress(f.progress, f.challenge, f.prices, w.factory);
  expect(JSON.stringify(f.progress)).toBe(bytes);
});

it.each(["load", "setBoard", "run", "queueStart", "queueFinish"] as const)(
  "keeps a %s failure distinct from corrupt progress and disposes",
  async (method) => {
    const f = fixture(),
      w = worker(f.challenge);
    w.api[method].mockRejectedValueOnce(new Error("Worker failed."));
    await expect(recheckProgress(f.progress, f.challenge, f.prices, w.factory)).rejects.toThrow(
      "challenge.unavailable",
    );
    expect(w.instance.dispose).toHaveBeenCalledTimes(1);
  },
);

it("reports a worker construction failure as unavailable without changing progress", async () => {
  const f = fixture(),
    before = JSON.stringify(f.progress);
  const factory = () => {
    throw new Error("Worker could not start.");
  };
  await expect(recheckProgress(f.progress, f.challenge, f.prices, factory)).rejects.toThrow(
    "challenge.unavailable",
  );
  expect(JSON.stringify(f.progress)).toBe(before);
});

it("does not label a missing current price table as corrupt saved progress", async () => {
  const f = fixture(),
    w = worker(f.challenge);
  await expect(recheckProgress(f.progress, f.challenge, {}, w.factory)).rejects.toThrow(
    "challenge.unavailable",
  );
  expect(w.api.load).not.toHaveBeenCalled();
  expect(w.instance.dispose).toHaveBeenCalledTimes(1);
});

it("keeps a pending burn-in unrun after checking all six stages", async () => {
  const f = fixture(6),
    w = worker(f.challenge);
  f.progress = beginBurnIn(f.progress, f.challenge);
  const before = JSON.stringify(f.progress);
  await recheckProgress(f.progress, f.challenge, f.prices, w.factory);
  expect(w.api.load).toHaveBeenCalledTimes(6);
  expect(w.api.run).toHaveBeenCalledTimes(6);
  expect(JSON.stringify(f.progress)).toBe(before);
});

it.each([true, false])("checks the recorded official burn-in, including pass=%s", async (pass) => {
  const f = fixture(6),
    w = worker(f.challenge, !pass);
  f.progress = finishBurnIn(
    beginBurnIn(f.progress, f.challenge),
    f.challenge,
    report(6, pass),
    hash(6),
  );
  const before = JSON.stringify(f.challenge);
  await recheckProgress(f.progress, f.challenge, f.prices, w.factory);
  const built = required(f.challenge.stages[required(f.progress.stages.at(-1)).stageId]);
  expect(w.api.load).toHaveBeenLastCalledWith(
    {
      ...built.spec,
      seed: f.challenge.spec.burnIn.seed,
      events: [...built.spec.events, ...f.challenge.spec.burnIn.events],
    },
    f.prices[built.spec.priceTable],
    built.spec.given.catalogVersion,
  );
  expect(w.api.setBoard).toHaveBeenLastCalledWith(required(f.progress.burnIn).board);
  expect(w.api.run).toHaveBeenLastCalledWith({
    par: built.par,
    hintTier: 0,
    timeline: false,
    visual: false,
  });
  expect(w.api.load).toHaveBeenCalledTimes(7);
  expect(JSON.stringify(f.challenge)).toBe(before);
  expect(w.instance.dispose).toHaveBeenCalledTimes(1);
});

it("rejects a changed pending final board without starting its run", async () => {
  const f = fixture(6),
    w = worker(f.challenge);
  f.progress = beginBurnIn(f.progress, f.challenge);
  required(f.progress.burnIn).board.parts = [];
  await expect(recheckProgress(f.progress, f.challenge, f.prices, w.factory)).rejects.toThrow(
    "challenge.invalidProgress",
  );
  expect(w.factory).not.toHaveBeenCalled();
});

it("runs Path stages without par and the Path burn-in from its own pack", async () => {
  const f = fixture(6);
  // The same chain on the Path lab. The mock worker runs no engine.
  for (const stage of f.challenge.spec.stages)
    (stage.level as { lab: unknown }).lab = { kind: "path" };
  const zero = "0".repeat(64);
  for (const pass of f.progress.stages) pass.inputHash = zero;
  const finished = finishBurnIn(beginBurnIn(f.progress, f.challenge), f.challenge, report(6), zero);
  const w = worker(f.challenge);
  await recheckProgress(finished, f.challenge, f.prices, w.factory);
  expect(w.calls).toEqual([
    ...Array.from({ length: 7 }, () => ["load", "setBoard", "run"]).flat(),
    "dispose",
  ]);
  for (const [index, saved] of f.progress.stages.entries())
    expect(w.api.run).toHaveBeenNthCalledWith(index + 1, {
      hintTier: saved.hintTier,
      timeline: true,
      visual: false,
    });
  const burnIn = w.api.load.mock.calls[6]?.[0];
  expect(burnIn?.id).toBe(`${f.challenge.spec.id}-burn-in`);
  expect(burnIn?.seed).toBe(f.challenge.spec.burnIn.seed);
  expect(w.api.run).toHaveBeenNthCalledWith(7, { hintTier: 0, timeline: true, visual: false });
});

it("runs one recheck at a time: the same saved attempt shares it, another one waits", async () => {
  const f = fixture(2),
    w = worker(f.challenge);
  let release!: () => void;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  const load = w.api.load.getMockImplementation();
  w.api.load.mockImplementationOnce(async (...args) => {
    await gate;
    return load?.(...args);
  });
  // A restore that runs again for the same attempt gets the running check.
  const first = recheckProgress(f.progress, f.challenge, f.prices, w.factory);
  const again = recheckProgress(f.progress, f.challenge, f.prices, w.factory);
  // A check of another attempt waits until the running one ends.
  const other = fixture(2),
    o = worker(other.challenge);
  other.progress.attemptId = "00000000-0000-4000-8000-000000000002";
  const later = recheckProgress(other.progress, other.challenge, other.prices, o.factory);
  await Promise.resolve();
  await Promise.resolve();
  expect(w.factory).toHaveBeenCalledTimes(1);
  expect(o.factory).not.toHaveBeenCalled();
  release();
  await Promise.all([first, again, later]);
  expect(w.factory).toHaveBeenCalledTimes(1);
  expect(o.factory).toHaveBeenCalledTimes(1);
  expect(w.calls.at(-1)).toBe("dispose");
  expect(w.calls.filter((call) => call === "load")).toHaveLength(2);
});
