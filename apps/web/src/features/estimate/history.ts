import { outcome, questionOfDay, shiftDay, tries, utcDay } from "@cogore/study/estimate";
import { type Change, recordAnswer, saveRows, studyOwner } from "../../state/study";
import { studyDb } from "../../state/study-db";

export type History = ReadonlyMap<string, readonly number[]>;
const key = (day: string) => `estimate:${day}`;

async function read(day: string, owner: string): Promise<number[]> {
  const row = await (await studyDb()).get(owner, "round", key(day));
  const data = row?.value;
  if (row?.deleted || !data || typeof data !== "object" || !("guesses" in data)) return [];
  const { guesses } = data;
  if (
    !Array.isArray(guesses) ||
    guesses.length > tries ||
    !guesses.every((n: unknown) => typeof n === "number" && Number.isFinite(n) && n > 0)
  )
    return [];
  return guesses;
}

export async function readWeek(end: string): Promise<History> {
  const owner = studyOwner();
  const days = Array.from({ length: 7 }, (_, i) => shiftDay(end, i - 6));
  return new Map(
    await Promise.all(days.map(async (day) => [day, await read(day, owner)] as const)),
  );
}

/** Check again inside the lock, so two open tabs cannot spend the same try. */
export async function saveTry(day: string, count: number, value: number) {
  const owner = studyOwner();
  const save = async () => {
    const { answer } = questionOfDay(day);
    const previous = await read(day, owner);
    if (previous.length !== count || outcome(previous, answer) !== "open") return previous;
    const guesses = [...previous, value];
    const result = outcome(guesses, answer);
    const row: Change = { kind: "round", key: key(day), value: { guesses } };
    if (result === "open" || day !== utcDay(Date.now())) await saveRows([row]);
    else {
      // The answer, XP and final round must land in the same database transaction.
      await recordAnswer(
        { lesson: "", question: `estimate-${day}`, correct: result !== "miss", source: "drill" },
        undefined,
        [row],
      );
    }
    return guesses;
  };
  return globalThis.navigator?.locks ? navigator.locks.request(key(day), save) : save();
}
