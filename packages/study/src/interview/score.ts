import type { Case } from "./schema.ts";

export type Mark = "weak" | "senior" | "staff";
export const marks: readonly Mark[] = ["weak", "senior", "staff"];
type Row = Case["rubric"][number];

/** From 0 (every row weak) to 1 (every row staff), by the weight of each row. */
export function roundScore(rubric: readonly Row[], given: Readonly<Record<string, Mark>>): number {
  const total = rubric.reduce((sum, row) => sum + row.weight, 0);
  const points = rubric.reduce(
    (sum, row) => sum + row.weight * (marks.indexOf(given[row.id] ?? "weak") / 2),
    0,
  );
  return points / total;
}
/** Half of the weight must reach staff on top of a senior round, and half must reach senior. */
export const levelOf = (score: number): Mark =>
  score >= 0.75 ? "staff" : score >= 0.4 ? "senior" : "weak";

const common = new Set(
  "about after also answer before between does each every first from give gives good have into more most much must name names only other over says same some than that their them then they this time what when where which with without work your".split(
    " ",
  ),
);
/** Word stems, so that "sharding" meets "shards". */
const stems = (text: string) =>
  new Set(
    (text.toLowerCase().match(/[a-z]{4,}/gu) ?? [])
      .filter((word) => !common.has(word))
      .map((word) => word.replace(/(?:ing|ers|er|ed|es|s)$/u, "").slice(0, 7)),
  );

/**
 * The lessons that fit a rubric row best, by the words that both use. A word that many
 * lessons share counts less. With no shared word it is the first lesson of the case.
 */
export function lessonsForRow(
  row: Row,
  lessons: readonly { id: string; text: string }[],
  count = 2,
): string[] {
  const wanted = stems([row.criterion, row.weak, row.senior, row.staff].join(" "));
  const words = lessons.map((lesson) => stems(lesson.text));
  const rare = (word: string) => 1 / words.filter((set) => set.has(word)).length;
  const ranked = lessons
    .map((lesson, index) => ({
      id: lesson.id,
      fit: [...(words[index] ?? [])]
        .filter((word) => wanted.has(word))
        .reduce((sum, word) => sum + rare(word), 0),
    }))
    .filter((lesson) => lesson.fit > 0)
    .sort((a, b) => b.fit - a.fit)
    .slice(0, count)
    .map((lesson) => lesson.id);
  return ranked.length ? ranked : lessons.slice(0, 1).map((lesson) => lesson.id);
}

/** A spoken answer is good when it had most strong marks and no weak one. */
export const spokenIsGood = (strong: number, of: number, weak: number) =>
  weak === 0 && strong >= Math.ceil(of * 0.6);
