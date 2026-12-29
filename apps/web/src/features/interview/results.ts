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
/** The newest round of each case, by case ID. The keys sort by time. */
export async function lastRounds(): Promise<Map<string, ScoredRound>> {
  const rows = await (await studyDb()).list(studyOwner(), "round");
  return new Map(
    rows.flatMap((row) => {
      const round = v.safeParse(RoundSchema, row.value);
      return round.success ? [[round.output.case, round.output] as const] : [];
    }),
  );
}
