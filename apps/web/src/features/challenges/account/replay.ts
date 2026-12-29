import { canonicalBoardJson } from "@cogore/board/canonical";
import {
  type BoardSnapshot,
  BoardSnapshotSchema,
  type TestReport,
  TestReportSchema,
} from "@cogore/schema";
import * as v from "valibot";
import type { ApiTypes } from "../../../lib/api";
import { type ChallengeProgress, newProgress, validateProgress } from "../progress";
import { AccountError, type Envelope, equal, type Receipt, type Scope } from "./types";

type Replay = ApiTypes["ChallengeReplay"];
type Summary = ApiTypes["ChallengeProgress"];
/** Compare with trusted catalog defaults without changing either saved board. */
function sameBoard(scope: Scope, left: BoardSnapshot, right: BoardSnapshot): boolean {
  try {
    return canonicalBoardJson(left, scope.defaults) === canonicalBoardJson(right, scope.defaults);
  } catch {
    throw new AccountError("invalid");
  }
}
function replayEvidence(scope: Scope, replay: Replay, envelope: Envelope, runId: string): Receipt {
  if (
    !replay ||
    replay.runId !== runId ||
    replay.attemptId !== envelope.attemptId ||
    replay.levelRef !== envelope.body.levelRef ||
    replay.contentVersion !== scope.identity.contentVersion ||
    replay.simVersion !== scope.identity.simVersion ||
    typeof replay.current !== "boolean" ||
    replay.verified !== true ||
    replay.seed !== envelope.body.seed ||
    replay.hintTier !== envelope.body.hintTier ||
    replay.inputHash !== envelope.inputHash ||
    !sameBoard(scope, replay.board as BoardSnapshot, envelope.body.board as BoardSnapshot) ||
    !equal(replay.report, envelope.body.clientReport)
  )
    throw new AccountError("invalid");
  return { ordinal: envelope.ordinal, runId, inputHash: replay.inputHash };
}
export function checkReplay(
  scope: Scope,
  replay: Replay,
  envelope: Envelope,
  runId: string,
): Receipt {
  const receipt = replayEvidence(scope, replay, envelope, runId);
  if (!replay.current) throw new AccountError("history");
  return receipt;
}
export function fromReplays(
  scope: Scope,
  summary: Summary,
  rows: Replay[],
): { progress: ChallengeProgress; receipts: Receipt[] } {
  if (!summary.current) throw new AccountError("history");
  if (
    summary.challengeId !== scope.identity.challengeId ||
    summary.contentVersion !== scope.identity.contentVersion ||
    summary.simVersion !== scope.identity.simVersion ||
    !Array.isArray(summary.stages) ||
    summary.stages.length > 6 ||
    summary.nextStage !== summary.stages.length ||
    rows.length !== summary.stages.length + (summary.finalResult ? 1 : 0)
  )
    throw new AccountError("invalid");
  for (const replay of rows)
    if (
      !replay ||
      !v.safeParse(BoardSnapshotSchema, replay.board).success ||
      !v.safeParse(TestReportSchema, replay.report).success
    )
      throw new AccountError("invalid");
  const progress = { ...newProgress(scope.identity), attemptId: summary.attemptId };
  const receipts: Receipt[] = [];
  for (const [index, stage] of summary.stages.entries()) {
    const expected = scope.challenge.spec.stages[index],
      replay = rows[index];
    if (
      !expected ||
      stage.stageId !== expected.id ||
      !replay ||
      !replay.report.pass ||
      stage.stars !== replay.report.stars
    )
      throw new AccountError("invalid");
    const envelope = {
      attemptId: summary.attemptId,
      ordinal: index + 1,
      inputHash: stage.inputHash,
      body: {
        levelRef: `challenge:${summary.challengeId}:${stage.stageId}`,
        seed: expected.level.seed,
        hintTier: stage.hintTier,
        board: replay.board,
        clientReport: replay.report,
      },
    } as Envelope;
    receipts.push(replayEvidence(scope, replay, envelope, stage.runId));
    progress.stages.push({
      stageId: stage.stageId,
      hintTier: stage.hintTier,
      board: replay.board as BoardSnapshot,
      report: replay.report as TestReport,
      inputHash: stage.inputHash,
    });
  }
  progress.revision = progress.stages.length;
  if (summary.finalResult) {
    const replay = rows.at(-1),
      last = progress.stages.at(-1);
    if (
      !replay ||
      !last ||
      progress.stages.length !== scope.challenge.spec.stages.length ||
      !equal(replay.board, last.board) ||
      summary.finalResult.passed !== replay.report.pass ||
      summary.finalResult.stars !== replay.report.stars
    )
      throw new AccountError("invalid");
    const envelope = {
      attemptId: summary.attemptId,
      ordinal: progress.stages.length + 1,
      inputHash: summary.finalResult.inputHash,
      body: {
        levelRef: `challenge:${summary.challengeId}:burn-in`,
        seed: scope.challenge.spec.burnIn.seed,
        hintTier: 0,
        board: last.board,
        clientReport: replay.report,
      },
    } as Envelope;
    receipts.push(replayEvidence(scope, replay, envelope, summary.finalResult.runId));
    progress.burnIn = {
      board: structuredClone(last.board),
      result: { report: replay.report as TestReport, inputHash: replay.inputHash },
    };
    progress.revision += 2;
  }
  const checked = validateProgress(progress, scope.identity, scope.challenge);
  if (rows.some((replay) => !replay.current)) throw new AccountError("history");
  return { progress: checked, receipts };
}
/** Merge only equal prefixes of the same attempt. Preserve a local pending final. */
export function mergeProgress(
  scope: Scope,
  local: ChallengeProgress | null,
  remote: ChallengeProgress,
): ChallengeProgress {
  if (!local) return remote;
  if (local.attemptId !== remote.attemptId) throw new AccountError("changed");
  for (let index = 0; index < Math.min(local.stages.length, remote.stages.length); index++) {
    const old = local.stages[index],
      next = remote.stages[index];
    if (
      !old ||
      !next ||
      !sameBoard(scope, old.board, next.board) ||
      !equal({ ...old, board: null }, { ...next, board: null })
    )
      throw new AccountError("changed");
  }
  if (remote.burnIn?.result) {
    if (local.burnIn && !sameBoard(scope, local.burnIn.board, remote.burnIn.board))
      throw new AccountError("changed");
    if (local.burnIn?.result && !equal(local.burnIn.result, remote.burnIn.result))
      throw new AccountError("changed");
  }
  const selected = remote.burnIn?.result || remote.revision > local.revision ? remote : local;
  if (selected === local) return local;
  // Keep the local prefix exact so queued request bodies remain immutable.
  const stages = remote.stages.map((stage, index) => local.stages[index] ?? stage);
  const last = stages.at(-1);
  return {
    ...remote,
    stages,
    burnIn:
      remote.burnIn && last
        ? { ...remote.burnIn, board: structuredClone(last.board) }
        : remote.burnIn,
  };
}
