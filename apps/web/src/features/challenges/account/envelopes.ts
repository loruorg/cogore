import type { ChallengeProgress } from "../progress";
import { validateProgress } from "../progress";
import { AccountError, attemptKey, type Envelope, equal, type Scope } from "./types";

/** A request is made once and kept byte-for-byte after a lost reply. */
export function makeEnvelopes(
  scope: Scope,
  progress: ChallengeProgress,
  durationMs: number,
): Envelope[] {
  validateProgress(progress, scope.identity, scope.challenge);
  if (!Number.isSafeInteger(durationMs) || durationMs < 0 || durationMs > 7 * 86400 * 1000)
    throw new AccountError("invalid");
  const common = {
    ownerId: scope.ownerId,
    attemptKey: attemptKey(scope.ownerId, progress),
    status: "waiting" as const,
    contentVersion: progress.contentVersion,
    attemptId: progress.attemptId,
  };
  const envelopes: Envelope[] = progress.stages.map((stage, index) => {
    const built = scope.challenge.stages[stage.stageId];
    if (!built) throw new AccountError("invalid");
    return {
      ...common,
      id: crypto.randomUUID(),
      ordinal: index + 1,
      inputHash: stage.inputHash,
      body: {
        levelRef: `challenge:${progress.challengeId}:${stage.stageId}`,
        mode: "challenge",
        board: structuredClone(stage.board),
        seed: built.spec.seed,
        clientReport: structuredClone(stage.report),
        hintTier: stage.hintTier,
        durationMs,
        editLog: null,
        edits: null,
        answer: null,
        checkpoints: [],
        lab: null,
      },
    };
  });
  if (progress.burnIn?.result) {
    envelopes.push({
      ...common,
      id: crypto.randomUUID(),
      ordinal: scope.challenge.spec.stages.length + 1,
      inputHash: progress.burnIn.result.inputHash,
      body: {
        levelRef: `challenge:${progress.challengeId}:burn-in`,
        mode: "challenge",
        board: structuredClone(progress.burnIn.board),
        seed: scope.challenge.spec.burnIn.seed,
        clientReport: structuredClone(progress.burnIn.result.report),
        hintTier: 0,
        durationMs,
        editLog: null,
        edits: null,
        answer: null,
        checkpoints: [],
        lab: null,
      },
    });
  }
  if (envelopes.length > 7) throw new AccountError("invalid");
  return envelopes;
}
export function checkTransition(previous: ChallengeProgress, next: ChallengeProgress): void {
  if (
    previous.attemptId !== next.attemptId ||
    next.revision !== previous.revision + 1 ||
    previous.challengeId !== next.challengeId ||
    previous.contentVersion !== next.contentVersion ||
    previous.simVersion !== next.simVersion ||
    previous.burnIn?.result ||
    !previous.stages.every((stage, index) => equal(stage, next.stages[index]))
  )
    throw new AccountError("changed");
  if (previous.burnIn && (!next.burnIn || !equal(previous.burnIn.board, next.burnIn.board)))
    throw new AccountError("changed");
}

/** Stored requests are untrusted. Bind every field to the captured local result. */
export function checkEnvelope(scope: Scope, progress: ChallengeProgress, envelope: Envelope): void {
  try {
    if (
      !/^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/u.test(envelope.id) ||
      !["waiting", "rejected", "blocked", "historical"].includes(envelope.status)
    )
      throw new AccountError("invalid");
    const expected = makeEnvelopes(scope, progress, envelope.body.durationMs ?? -1).find(
      (row) => row.ordinal === envelope.ordinal,
    );
    if (!expected || !equal({ ...expected, id: envelope.id, status: envelope.status }, envelope))
      throw new AccountError("invalid");
  } catch (cause) {
    if (cause instanceof AccountError) throw cause;
    throw new AccountError("invalid");
  }
}
