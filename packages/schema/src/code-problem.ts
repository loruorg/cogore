import * as v from "valibot";
import type { CodeDifficulty, CodeProblem } from "../generated/content.js";
import { CodeProblemSchema } from "../generated/validators.js";

/** Easy first: the order of the `/code/` list. */
export const CODE_DIFFICULTIES: readonly CodeDifficulty[] = ["easy", "medium", "hard"];

/**
 * Checks the shape and the text limits of one problem file. `cogore content lint code`
 * also checks the rubric weights, the word limit and the concept and level links.
 */
export function parseCodeProblem(input: unknown, file: string): CodeProblem {
  const result = v.safeParse(CodeProblemSchema, input);
  if (!result.success) {
    const issue = result.issues[0];
    throw new TypeError(`${file}: ${v.getDotPath(issue) ?? "root"}: ${issue.message}`);
  }
  return result.output as CodeProblem;
}
