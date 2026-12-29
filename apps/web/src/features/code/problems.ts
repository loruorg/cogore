import { readCodeProblems } from "@cogore/content/code";
import type { CodeProblem } from "@cogore/schema";

let problems: CodeProblem[] | undefined;

/** Build only. Every code problem, read once per build: level and concept pages ask too. */
export function readProblems(): CodeProblem[] {
  problems ??= readCodeProblems();
  return problems;
}
