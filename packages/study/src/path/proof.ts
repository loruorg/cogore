import { shuffle } from "../session/grade.ts";

export const proofLength = 6;
export const proofPass = 5;

/** Draw from different modules before returning to one. Short courses can use a lesson
 * more than once, but a test never repeats a question. */
export function mixedTest<T>(
  modules: readonly (readonly string[])[],
  bank: ReadonlyMap<string, readonly T[]>,
  seed: string,
) {
  const mix = <U>(entries: readonly U[], key: string) =>
    shuffle(entries.length, `${seed}/${key}`).map((i) => entries[i] as U);
  const groups = mix(modules, "modules").map((lessons, index) =>
    mix(lessons, String(index)).map((lesson) => ({
      lesson,
      questions: mix(bank.get(lesson) ?? [], lesson),
    })),
  );
  const result: { lesson: string; question: T }[] = [];
  while (result.length < proofLength) {
    const before = result.length;
    for (const group of groups) {
      const entry = group.shift();
      if (!entry) continue;
      const question = entry.questions.pop();
      if (question === undefined) throw new Error(`Add questions for ${entry.lesson}.`);
      result.push({ lesson: entry.lesson, question });
      if (entry.questions.length) group.push(entry);
      if (result.length === proofLength) break;
    }
    if (result.length === before) throw new Error("Add more questions to the course.");
  }
  return result;
}
