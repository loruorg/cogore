import type { Tried } from "@cogore/study/drill";
import { finishStep, readAnswers, recordAnswer, studyOwner } from "../../state/study";
import { studyDb } from "../../state/study-db";
import { addCard } from "../../state/study-review";
import type { Result } from "./Round";

const missedKey = (id: string) => `missed-draw:${id}`;
export async function missedSeeds(ids: string[]) {
  const seeds = new Map<string, number>();
  if (!ids.length) return seeds;
  const db = await studyDb();
  const owner = studyOwner();
  await Promise.all(
    ids.map(async (id) => {
      const row = await db.get(owner, "local", missedKey(id));
      const seed = (row?.value as { seed?: unknown } | undefined)?.seed;
      if (typeof seed === "number") seeds.set(id, seed);
    }),
  );
  return seeds;
}

/** Drill results in the answer log of this device. The question ID is the drill ID. */
export async function readTried(): Promise<Tried[]> {
  return (await readAnswers())
    .filter((answer) => answer.source === "drill")
    .map(({ question, correct, at }) => ({ drill: question, correct, at }));
}

export async function saveResult({ question, outcome, ms }: Result) {
  const { drill } = question;
  const correct = outcome === "right";
  await recordAnswer(
    {
      lesson: drill.lessons[0] ?? "",
      question: drill.id,
      correct,
      source: "drill",
      ms,
    },
    correct ? 1 : 0,
    correct ? [] : [{ kind: "local", key: missedKey(drill.id), value: { seed: question.seed } }],
  );
  if (correct) await finishStep("drill", drill.id);
}

/** A drill that is in review keeps its schedule. */
export async function addToReview(ids: readonly string[]) {
  for (const id of ids) await addCard(`drill:${id}`);
}
