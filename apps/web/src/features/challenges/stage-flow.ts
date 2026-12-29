import type {
  BoardSnapshot,
  BuiltBoss,
  BuiltChallenge,
  BuiltLevel,
  BurnIn,
  ChallengeStage,
  CoreBossText,
  LevelSpec,
  LevelText,
} from "@cogore/schema";

/** The words of one staged run. A challenge has all fields; a core boss has no focus, burn-in line or attribution. */
export interface StageFlowText {
  title: string;
  brief: string;
  focus?: string;
  burnIn?: string;
  attribution?: string;
  stages: Record<string, LevelText>;
}

/** The work-queue lab keeps its own rules: identical givens and burn-in events in authored order. */
export const isQueueLevel = (level: LevelSpec) => level.lab?.kind === "workQueue";

/**
 * The board that a carried stage starts from: the carried board plus each given part, zone
 * and connection whose ID is not on it yet. This is the CLI rule (challenge `carry`).
 */
export function carry(board: BoardSnapshot, given: BoardSnapshot): BoardSnapshot {
  const next = structuredClone(board);
  const add = <T extends { id: string }>(items: T[], from: readonly T[]) => {
    for (const item of from)
      if (!items.some((known) => known.id === item.id)) items.push(structuredClone(item));
  };
  add(next.parts, given.parts);
  add(next.zones, given.zones);
  add(next.connections, given.connections);
  return next;
}

/** Stage 1 starts from its given board; a carried stage from the passed board before it. */
export function startBoard(stage: ChallengeStage, prior: BoardSnapshot | undefined): BoardSnapshot {
  if (!stage.carryBoard || !prior) return stage.level.given;
  return isQueueLevel(stage.level) ? prior : carry(prior, stage.level.given);
}

/** The hidden final run: the final stage with the burn-in seed and the burn-in events added. */
export function burnInLevel(level: LevelSpec, burnIn: BurnIn): LevelSpec {
  const events = [...level.events, ...burnIn.events];
  // A stable sort by time, as the CLI does for every stage flow except the queue lab.
  if (!isQueueLevel(level)) events.sort((a, b) => a.at - b.at);
  return { ...level, seed: burnIn.seed, events };
}

/** The deterministic run hash as 64 lowercase hex digits. */
export function hashHex(hash: readonly number[]): string {
  return hash.map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

/** A core boss in the challenge stage shape, so one stage flow and one progress store serve both. */
export function bossChallenge(boss: BuiltBoss): BuiltChallenge {
  return {
    spec: {
      id: boss.spec.id,
      product: "",
      focus: "",
      prerequisites: [],
      stages: [...boss.spec.stages],
      burnIn: boss.spec.burnIn,
    },
    stages: boss.stages,
  };
}

export function bossWords(text: CoreBossText): StageFlowText {
  return { title: text.title, brief: text.brief, stages: text.stages };
}

/** One option set for a stage run, so a reload re-checks the same report. */
export function runOptions(built: BuiltLevel, hintTier: number) {
  return { par: built.par, hintTier, timeline: !isQueueLevel(built.spec), visual: false };
}
