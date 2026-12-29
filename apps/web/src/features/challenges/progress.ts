import {
  type BoardSnapshot,
  BoardSnapshotSchema,
  type BuiltChallenge,
  type TestReport,
  TestReportSchema,
} from "@cogore/schema";
import * as v from "valibot";
import { openChallengeDB } from "./account/db";

export interface ChallengeIdentity {
  challengeId: string;
  contentVersion: string;
  simVersion: string;
}
export interface StagePass {
  stageId: string;
  hintTier: number;
  board: BoardSnapshot;
  report: TestReport;
  inputHash: string;
}
export interface ChallengeProgress extends ChallengeIdentity {
  schema: 1;
  attemptId: string;
  revision: number;
  stages: StagePass[];
  burnIn: null | {
    board: BoardSnapshot;
    result: null | { report: TestReport; inputHash: string };
  };
}
const hashSchema = v.pipe(v.string(), v.regex(/^[a-f0-9]{64}$/u));
const progressSchema = v.strictObject({
  schema: v.literal(1),
  challengeId: v.string(),
  contentVersion: v.string(),
  simVersion: v.string(),
  attemptId: v.pipe(v.string(), v.uuid()),
  revision: v.pipe(v.number(), v.safeInteger(), v.minValue(0)),
  stages: v.pipe(
    v.array(
      v.strictObject({
        stageId: v.string(),
        hintTier: v.pipe(v.number(), v.safeInteger(), v.minValue(0), v.maxValue(3)),
        board: BoardSnapshotSchema,
        report: TestReportSchema,
        inputHash: hashSchema,
      }),
    ),
    v.maxLength(6),
  ),
  burnIn: v.nullable(
    v.strictObject({
      board: BoardSnapshotSchema,
      result: v.nullable(v.strictObject({ report: TestReportSchema, inputHash: hashSchema })),
    }),
  ),
});

/** Local progress grants no server result. The server verifies each submitted board. */
export function validateProgress(
  value: unknown,
  identity: ChallengeIdentity,
  challenge: BuiltChallenge,
): ChallengeProgress {
  const parsed = v.safeParse(progressSchema, value);
  if (!parsed.success) throw new Error("challenge.invalidProgress");
  const progress = parsed.output as ChallengeProgress;
  if (
    progress.challengeId !== identity.challengeId ||
    progress.contentVersion !== identity.contentVersion ||
    progress.simVersion !== identity.simVersion ||
    challenge.spec.id !== identity.challengeId ||
    progress.stages.length > challenge.spec.stages.length ||
    progress.revision !==
      progress.stages.length + (progress.burnIn ? 1 : 0) + (progress.burnIn?.result ? 1 : 0)
  )
    throw new Error("challenge.invalidProgress");
  for (const [index, pass] of progress.stages.entries()) {
    const stage = challenge.spec.stages[index];
    if (
      !stage ||
      pass.stageId !== stage.id ||
      !pass.report.pass ||
      pass.report.simVersion !== identity.simVersion ||
      pass.board.catalogVersion !== stage.level.given.catalogVersion ||
      pass.board.priceTable !== stage.level.priceTable ||
      pass.report.stars < 1 ||
      pass.report.stars > 3
    )
      throw new Error("challenge.invalidProgress");
  }
  if (progress.burnIn) {
    const last = progress.stages.at(-1);
    if (
      progress.stages.length !== challenge.spec.stages.length ||
      !last ||
      JSON.stringify(progress.burnIn.board) !== JSON.stringify(last.board) ||
      (progress.burnIn.result &&
        (progress.burnIn.result.report.simVersion !== identity.simVersion ||
          progress.burnIn.result.report.stars < 0 ||
          progress.burnIn.result.report.stars > 3))
    )
      throw new Error("challenge.invalidProgress");
  }
  return progress;
}

export function newProgress(identity: ChallengeIdentity): ChallengeProgress {
  return {
    ...identity,
    schema: 1,
    attemptId: crypto.randomUUID(),
    revision: 0,
    stages: [],
    burnIn: null,
  };
}

export function passStage(
  progress: ChallengeProgress,
  challenge: BuiltChallenge,
  pass: StagePass,
): ChallengeProgress {
  if (progress.burnIn || challenge.spec.stages[progress.stages.length]?.id !== pass.stageId)
    throw new Error("challenge.changed");
  return validateProgress(
    {
      ...progress,
      revision: progress.revision + 1,
      stages: [...progress.stages, structuredClone(pass)],
    },
    progress,
    challenge,
  );
}

export function beginBurnIn(
  progress: ChallengeProgress,
  challenge: BuiltChallenge,
): ChallengeProgress {
  if (progress.burnIn) return progress;
  const last = progress.stages.at(-1);
  if (!last || progress.stages.length !== challenge.spec.stages.length)
    throw new Error("challenge.changed");
  return validateProgress(
    {
      ...progress,
      revision: progress.revision + 1,
      burnIn: { board: structuredClone(last.board), result: null },
    },
    progress,
    challenge,
  );
}

export function finishBurnIn(
  progress: ChallengeProgress,
  challenge: BuiltChallenge,
  report: TestReport,
  inputHash: string,
): ChallengeProgress {
  if (!progress.burnIn || progress.burnIn.result) throw new Error("challenge.changed");
  return validateProgress(
    {
      ...progress,
      revision: progress.revision + 1,
      burnIn: { ...progress.burnIn, result: { report, inputHash } },
    },
    progress,
    challenge,
  );
}

const key = (id: ChallengeIdentity) =>
  JSON.stringify([id.challengeId, id.contentVersion, id.simVersion]);
const database = openChallengeDB;

export async function readProgress(identity: ChallengeIdentity, challenge: BuiltChallenge) {
  const db = await database();
  try {
    const saved = await db.get("progress", key(identity));
    return {
      progress: saved !== undefined ? validateProgress(saved, identity, challenge) : null,
      older:
        saved === undefined &&
        (await db.countFromIndex("progress", "challenge", identity.challengeId)) > 0,
    };
  } finally {
    db.close();
  }
}

/** A stale tab cannot replace a newer stage or a recorded final result. */
export async function writeProgress(next: ChallengeProgress, previous: ChallengeProgress | null) {
  const db = await database();
  try {
    const tx = db.transaction("progress", "readwrite");
    const saved = await tx.store.get(key(next));
    if (
      previous
        ? !saved || saved.attemptId !== previous.attemptId || saved.revision !== previous.revision
        : saved !== undefined
    ) {
      await tx.done;
      throw new Error("challenge.changed");
    }
    await tx.store.put(next, key(next));
    await tx.done;
  } finally {
    db.close();
  }
}

/** Keep the old attempt, including invalid data, before an explicit fresh start. */
export async function restartProgress(identity: ChallengeIdentity) {
  const db = await database();
  try {
    const tx = db.transaction("progress", "readwrite");
    const previous = await tx.store.get(key(identity));
    if (previous !== undefined)
      await tx.store.put(previous, `${key(identity)}:archive:${crypto.randomUUID()}`);
    const next = newProgress(identity);
    await tx.store.put(next, key(identity));
    await tx.done;
    return next;
  } finally {
    db.close();
  }
}
