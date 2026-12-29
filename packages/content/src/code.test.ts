import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CodeProblem } from "@cogore/schema";
import { afterEach, describe, expect, it } from "vitest";
import { codeProblemFolder, readCodeProblems } from "./code.js";

const fixture = (): CodeProblem =>
  JSON.parse(
    readFileSync(new URL("../../schema/fixtures/code-problem.json", import.meta.url), "utf8"),
  );
const folders: string[] = [];
function folderWith(files: Record<string, unknown>): string {
  const folder = mkdtempSync(join(tmpdir(), "cogore-code-"));
  folders.push(folder);
  for (const [name, value] of Object.entries(files))
    writeFileSync(join(folder, name), JSON.stringify(value));
  return folder;
}
afterEach(() => {
  for (const folder of folders.splice(0)) rmSync(folder, { recursive: true });
});

describe("code problems", () => {
  it("finds the content folder from any folder in the workspace", () => {
    const content = fileURLToPath(new URL("..", import.meta.url));
    expect(codeProblemFolder(join(content, "../../apps/web"))).toBe(join(content, "code"));
  });

  it("reads every source problem with a unique ID", () => {
    const problems = readCodeProblems();
    expect(new Set(problems.map((problem) => problem.id)).size).toBe(problems.length);
  });

  it("sorts easy first, then by minutes and title", () => {
    const base = fixture();
    const problems = readCodeProblems(
      folderWith({
        "hard-one.json": { ...base, id: "hard-one", difficulty: "hard", minutes: 30 },
        "b-easy.json": { ...base, id: "b-easy", title: "B", minutes: 40 },
        "a-easy.json": { ...base, id: "a-easy", title: "A", minutes: 40 },
        "bike-dock.json": base,
        "notes.txt": "not a problem",
      }),
    );
    expect(problems.map((problem) => problem.id)).toEqual([
      "bike-dock",
      "a-easy",
      "b-easy",
      "hard-one",
    ]);
  });

  it("rejects a wrong file name and a broken shape with the file and the path", () => {
    expect(() => readCodeProblems(folderWith({ "other.json": fixture() }))).toThrow(
      "other.json: the problem ID must match the file name.",
    );
    const long = { ...fixture(), brief: "x".repeat(281) };
    expect(() => readCodeProblems(folderWith({ "bike-dock.json": long }))).toThrow(
      /bike-dock\.json: brief: /,
    );
  });

  it("has no problems when the folder is missing", () => {
    expect(readCodeProblems(join(tmpdir(), "cogore-code-missing"))).toEqual([]);
  });
});
