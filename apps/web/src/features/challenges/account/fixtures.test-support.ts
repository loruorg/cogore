import { readFileSync } from "node:fs";
import type {
  BoardSnapshot,
  BuiltChallenge,
  ChallengeSpec,
  PartSpec,
  TestReport,
} from "@cogore/schema";
import { catalogDefaults } from "../../../../../../packages/board/src/model/tune-controls";
import type { ApiTypes } from "../../../lib/api";
import {
  beginBurnIn,
  type ChallengeProgress,
  finishBurnIn,
  newProgress,
  passStage,
} from "../progress";
import { makeEnvelopes } from "./envelopes";
import type { AccountView, Envelope, Scope } from "./types";

const content = new URL(
  "../../../../../../crates/cli/tests/fixtures/work-queue-v1/challenges/",
  import.meta.url,
);
const spec = JSON.parse(readFileSync(new URL("work-queue.json", content), "utf8")) as ChallengeSpec;
export const board = JSON.parse(
  readFileSync(new URL("work-queue.ref.json", content), "utf8"),
) as BoardSnapshot;
export const challenge: BuiltChallenge = {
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
export const scope: Scope = {
  ownerId: "owner-a",
  prices: {},
  defaults: catalogDefaults(
    new Map(
      [...new Set(board.parts.map((part) => part.type))].map((id) => [
        id,
        JSON.parse(
          readFileSync(
            new URL(`../../../../../../packages/content/catalog/parts/${id}.json`, import.meta.url),
            "utf8",
          ),
        ) as PartSpec,
      ]),
    ),
  ),
  challenge,
  identity: {
    challengeId: spec.id,
    contentVersion: "test-v1",
    simVersion: spec.stages[0]?.level.simVersion ?? "",
  },
};
// These reports test client state boundaries. Native verification is covered separately.
export const report: TestReport = {
  simVersion: scope.identity.simVersion,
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
export function progress(count = 1, final: "none" | "pending" | "passed" | "failed" = "none") {
  let value = newProgress(scope.identity);
  for (const [index, stage] of spec.stages.slice(0, count).entries())
    value = passStage(value, challenge, {
      stageId: stage.id,
      board,
      report,
      inputHash: String(index + 1).repeat(64),
      hintTier: 0,
    });
  if (final !== "none") value = beginBurnIn(value, challenge);
  if (final === "passed" || final === "failed")
    value = finishBurnIn(
      value,
      challenge,
      { ...report, pass: final === "passed", stars: final === "passed" ? 3 : 0 },
      "a".repeat(64),
    );
  return value;
}
export function view(value: ChallengeProgress): AccountView {
  return {
    active: { ownerId: scope.ownerId, attemptId: value.attemptId, generation: crypto.randomUUID() },
    attempt: {
      ownerId: scope.ownerId,
      guestAttemptId: null,
      guestDraftStage: null,
      historical: false,
      progress: structuredClone(value),
      receipts: [],
    },
  };
}
export function replay(
  envelope: Envelope,
  runId = `run-${envelope.ordinal}`,
): ApiTypes["ChallengeReplay"] {
  return {
    runId,
    attemptId: envelope.attemptId,
    levelRef: envelope.body.levelRef,
    contentVersion: scope.identity.contentVersion,
    simVersion: scope.identity.simVersion,
    current: true,
    verified: true,
    seed: envelope.body.seed,
    hintTier: envelope.body.hintTier ?? 0,
    inputHash: envelope.inputHash,
    boardHash: "b".repeat(64),
    board: envelope.body.board,
    report: envelope.body.clientReport,
  };
}
export function remote(value: ChallengeProgress) {
  const envelopes = makeEnvelopes(scope, value, 100);
  const rows = envelopes.map((envelope) => replay(envelope));
  const final = value.burnIn?.result;
  const summary: ApiTypes["ChallengeProgress"] = {
    ...scope.identity,
    attemptId: value.attemptId,
    current: true,
    nextStage: value.stages.length,
    stages: value.stages.map((stage, index) => ({
      stageId: stage.stageId,
      runId: `run-${index + 1}`,
      inputHash: stage.inputHash,
      hintTier: stage.hintTier,
      stars: stage.report.stars,
    })),
    finalResult: final
      ? {
          runId: "run-7",
          inputHash: final.inputHash,
          passed: final.report.pass,
          stars: final.report.stars,
        }
      : null,
  };
  return { summary, rows };
}
