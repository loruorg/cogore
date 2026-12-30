import type { Mark } from "@cogore/study/interview";
import * as v from "valibot";
import { finishStep, logKey, saveRows, studyOwner } from "../../state/study";
import { studyDb } from "../../state/study-db";

/** The scored rounds of this device or account. A scored case is a finished step of a path. */
const RoundSchema = v.object({
  case: v.string(),
  at: v.string(),
  /** From 0 to 1. */
  score: v.number(),
  marks: v.record(v.string(), v.picklist(["weak", "senior", "staff"])),
  ms: v.number(),
});
export type ScoredRound = v.InferOutput<typeof RoundSchema>;

export async function saveRound(round: {
  case: string;
  score: number;
  marks: Record<string, Mark>;
  ms: number;
}) {
  await saveRows([
    { kind: "round", key: logKey(), value: { ...round, at: new Date().toISOString() } },
  ]);
  await finishStep("case", round.case);
}
const week = 7 * 24 * 60 * 60 * 1000;

/** A repeat round updates the displayed score without postponing the follow-up. */
export async function lastRounds() {
  const rows = await (await studyDb()).list(studyOwner(), "round");
  const latest = new Map<string, ScoredRound & { followUpAt: number }>();
  for (const row of rows) {
    const round = v.safeParse(RoundSchema, row.value);
    if (!round.success) continue;
    const item = round.output;
    const time = Date.parse(item.at);
    if (!Number.isFinite(time)) continue;
    const prior = latest.get(item.case);
    const newest = prior && Date.parse(prior.at) > time ? prior : item;
    latest.set(item.case, {
      ...newest,
      followUpAt: Math.min(prior?.followUpAt ?? Infinity, time + week),
    });
  }
  return latest;
}
