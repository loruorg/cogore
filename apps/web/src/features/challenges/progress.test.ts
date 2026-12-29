import { readFileSync } from "node:fs";
import type { BoardSnapshot, BuiltChallenge, ChallengeSpec, TestReport } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import {
  beginBurnIn,
  finishBurnIn,
  newProgress,
  passStage,
  type StagePass,
  validateProgress,
} from "./progress";

const content = new URL(
  "../../../../../crates/cli/tests/fixtures/work-queue-v1/challenges/",
  import.meta.url,
);
const spec = JSON.parse(readFileSync(new URL("work-queue.json", content), "utf8")) as ChallengeSpec;
const board = JSON.parse(
  readFileSync(new URL("work-queue.ref.json", content), "utf8"),
) as BoardSnapshot;
const challenge: BuiltChallenge = {
  spec,
  stages: Object.fromEntries(
    spec.stages.map((stage) => [
      stage.id,
      {
        spec: stage.level,
        par: { costUsdMonth: 0, p99Ms: 0, parts: 6 },
        boards: {},
      },
    ]),
  ),
};
const identity = {
  challengeId: spec.id,
  contentVersion: "test-v1",
  simVersion: spec.stages[0]?.level.simVersion ?? "",
};
const report: TestReport = {
  simVersion: identity.simVersion,
  pass: true,
  targets: [],
  limits: [],
  costUsdMonth: 0,
  invoice: [],
  p50Ms: 0,
  p99Ms: 0,
  parts: 6,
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
  stars: 3,
  compositeScore: 100,
  bottleneck: null,
  ticksCompleted: 1,
};
const pass = (stageId: string): StagePass => ({
  stageId,
  board,
  report,
  inputHash: "a".repeat(64),
  hintTier: 0,
});
function allStages() {
  let progress = newProgress(identity);
  for (const stage of spec.stages) progress = passStage(progress, challenge, pass(stage.id));
  return progress;
}

describe("saved challenge progression", () => {
  it("carries each captured board and keeps each stage score", () => {
    const initial = newProgress(identity);
    const captured = pass("s1");
    const next = passStage(initial, challenge, captured);
    captured.board = { ...board, parts: [] };
    expect(initial.stages).toHaveLength(0);
    expect(next.stages[0]?.board.parts).toHaveLength(6);
    expect(next.stages[0]?.report.stars).toBe(3);
    expect(next.revision).toBe(1);
  });
  it("requires a passing result in stage order", () => {
    expect(() => passStage(newProgress(identity), challenge, pass("s2"))).toThrow();
    expect(() =>
      passStage(newProgress(identity), challenge, {
        ...pass("s1"),
        report: { ...report, pass: false },
      }),
    ).toThrow();
    const next = passStage(newProgress(identity), challenge, pass("s1"));
    expect(() => passStage(next, challenge, pass("s1"))).toThrow();
  });
  it("starts one final attempt only after all stages", () => {
    expect(() => beginBurnIn(newProgress(identity), challenge)).toThrow();
    const stages = allStages(),
      pending = beginBurnIn(stages, challenge);
    expect(pending.burnIn?.board).toEqual(stages.stages.at(-1)?.board);
    expect(beginBurnIn(pending, challenge)).toBe(pending);
    expect(pending.revision).toBe(7);
  });
  it("records a failed official result once without allowing replay to replace it", () => {
    const pending = beginBurnIn(allStages(), challenge);
    const done = finishBurnIn(
      pending,
      challenge,
      { ...report, pass: false, stars: 0 },
      "b".repeat(64),
    );
    expect(done.burnIn?.result?.report.pass).toBe(false);
    expect(done.revision).toBe(8);
    expect(() => finishBurnIn(done, challenge, report, "c".repeat(64))).toThrow();
    expect(() => passStage(done, challenge, pass("s6"))).toThrow();
  });
  it("rejects changed challenge, content and simulator identities", () => {
    const next = allStages();
    for (const name of ["challengeId", "contentVersion", "simVersion"] as const)
      expect(() => validateProgress({ ...next, [name]: "changed" }, identity, challenge)).toThrow();
  });
  it("rejects unknown fields, bad hashes, invalid hints and skipped revisions", () => {
    const next = allStages();
    for (const bad of [
      { ...next, source: {} },
      { ...next, revision: 100 },
      { ...next, stages: [{ ...pass("s1"), inputHash: "bad" }] },
      { ...next, stages: [{ ...pass("s1"), hintTier: 4 }] },
    ])
      expect(() => validateProgress(bad, identity, challenge)).toThrow();
  });
  it("rejects a substituted final board and invalid recorded stars", () => {
    const pending = beginBurnIn(allStages(), challenge);
    expect(() =>
      validateProgress(
        { ...pending, burnIn: { board: { ...board, parts: [] }, result: null } },
        identity,
        challenge,
      ),
    ).toThrow();
    for (const stars of [-1, 4, 0.5])
      expect(() =>
        finishBurnIn(pending, challenge, { ...report, stars }, "b".repeat(64)),
      ).toThrow();
  });
  it("preserves the pending official board across a storage round trip", () => {
    const pending = beginBurnIn(allStages(), challenge);
    expect(validateProgress(JSON.parse(JSON.stringify(pending)), identity, challenge)).toEqual(
      pending,
    );
  });
});
