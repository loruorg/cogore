import type { CodeProblem } from "@cogore/schema";

export const CODE_PATH = "/code";
export const problemPath = (id: string) => `${CODE_PATH}/${id}`;
export const practicePath = (id: string) => `${CODE_PATH}/${id}/practice`;
/** The route pattern of the practice page (optional-routes.mjs). */
export const PRACTICE_ROUTE = "/code/[slug]/practice";

/** The problems that name a level or a concept, for the "Code it" links. */
export function problemsFor(
  problems: readonly CodeProblem[],
  field: "relatedLevels" | "concepts",
  id: string,
): CodeProblem[] {
  return problems.filter((problem) => problem[field].includes(id));
}

/**
 * The page description: 120 to 155 characters (tools/seo-check.mjs). The brief, then the
 * first tail that keeps it in range; a brief that is too long ends at a whole sentence.
 */
export function problemDescription(brief: string, tails: readonly string[]): string {
  const length = (value: string) => [...value].length;
  const fit = (value: string) => {
    if (length(value) <= 155) return value;
    const cut = [...value].slice(0, 155).join("");
    const sentence = cut.lastIndexOf(". ");
    if (sentence >= 119) return cut.slice(0, sentence + 1);
    return `${cut.slice(0, cut.lastIndexOf(" "))}.`.replace(/[,;:]\.$/u, ".");
  };
  const sentences = brief.trim().match(/[^.!?]+[.!?]+(?=\s|$)/gu) ?? [brief.trim()];
  for (let count = sentences.length; count > 0; count--) {
    const start = sentences.slice(0, count).join("").trim();
    for (const tail of tails) {
      const value = `${start} ${tail}`;
      if (length(value) >= 120 && length(value) <= 155) return value;
    }
  }
  return fit(`${brief.trim()} ${tails[0] ?? ""}`);
}
