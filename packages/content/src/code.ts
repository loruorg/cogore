// Build only (Node): the English code practice problems in `packages/content/code/`.
// Call it from Astro page code. A browser island gets the problem as props.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { CODE_DIFFICULTIES, type CodeProblem, parseCodeProblem } from "@cogore/schema";

/** `packages/content/code` of the workspace that holds `start`. */
export function codeProblemFolder(start = process.cwd()): string {
  for (let folder = start; ; folder = dirname(folder)) {
    if (existsSync(join(folder, "pnpm-workspace.yaml")))
      return join(folder, "packages/content/code");
    if (dirname(folder) === folder) throw new Error("The workspace root is not found.");
  }
}

/** Every problem: easy first, then by minutes, then by title. The file name is the ID. */
export function readCodeProblems(folder = codeProblemFolder()): CodeProblem[] {
  if (!existsSync(folder)) return [];
  return readdirSync(folder)
    .filter((name) => name.endsWith(".json"))
    .map((name) => {
      const problem = parseCodeProblem(JSON.parse(readFileSync(join(folder, name), "utf8")), name);
      if (`${problem.id}.json` !== name)
        throw new Error(`${name}: the problem ID must match the file name.`);
      return problem;
    })
    .sort(
      (a, b) =>
        CODE_DIFFICULTIES.indexOf(a.difficulty) - CODE_DIFFICULTIES.indexOf(b.difficulty) ||
        a.minutes - b.minutes ||
        a.title.localeCompare(b.title, "en"),
    );
}
