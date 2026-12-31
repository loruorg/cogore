import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { answerParts, answerText, facts, keyFacts, uploadFacts } from "./facts";

const root = fileURLToPath(new URL("../../../../", import.meta.url));
const counts = {
  levels: 306,
  worlds: 18,
  lessons: 325,
  paths: 9,
  courses: 30,
  labs: 62,
  cases: 22,
  drills: 34,
  languages: 11,
};

describe("the facts of the site", () => {
  it("has 8 to 15 questions, each with its own id and a sentence as the answer", () => {
    const list = facts(counts);
    expect(list.length).toBeGreaterThanOrEqual(8);
    expect(list.length).toBeLessThanOrEqual(15);
    expect(new Set(list.map(({ id }) => id)).size).toBe(list.length);
    for (const { question, answer } of list) {
      expect(question).toMatch(/\?$/u);
      expect(answer).toMatch(/\.$/u);
    }
    expect(keyFacts(counts).map(({ id }) => id)).toEqual(["what", "cost", "start", "different"]);
  });
  it("reads the links of an answer", () => {
    expect(answerParts("Open [a path](/paths) now.")).toEqual([
      { text: "Open " },
      { text: "a path", href: "/paths" },
      { text: " now." },
    ]);
    expect(answerText("Open [a path](/paths) now.")).toBe("Open a path now.");
    expect(answerParts("Add `--yes`.")).toEqual([
      { text: "Add " },
      { text: "--yes", code: true },
      { text: "." },
    ]);
  });
  it("links only to content that exists", () => {
    const sources: Record<string, string> = {
      "/paths/pretraining": "packages/content/study/paths/pretraining.yaml",
      "/play/signal-01": "packages/content/levels/signal/signal-01.json",
      "/lessons/kv-cache-memory.md":
        "packages/content/study/lessons/inference/kv-cache-memory.yaml",
      "/paths": "apps/web/src/pages/paths/index.astro",
      "/guides/cogore-in-your-ai-assistant":
        "apps/web/src/content/guides/cogore-in-your-ai-assistant.md",
      "/open-source": "apps/web/src/pages/open-source.astro",
      "/llms.txt": "apps/web/src/pages/llms.txt.ts",
    };
    for (const { answer } of facts(counts))
      for (const { href } of answerParts(answer))
        if (href) expect(existsSync(root + sources[href]), href).toBe(true);
  });
  it("gives the README the same words", () => {
    const readme = readFileSync(`${root}README.md`, "utf8");
    for (const { id, answer } of keyFacts(counts))
      if (id === "cost" || id === "different") expect(readme).toContain(answer);
  });
  it("states the limits of the upload scripts", () => {
    const [upload, agent] = uploadFacts.map(({ answer }) => answer);
    const unix = readFileSync(`${root}apps/web/public/code/submit.sh`, "utf8");
    expect(unix).toContain("file_max=102400");
    expect(unix).toContain("total_max=204800");
    expect(upload).toContain("100 KB for each file and 200 KB in all");
    for (const option of ["--yes", "--notes"]) {
      expect(unix).toContain(`${option})`);
      expect(agent).toContain(option);
    }
  });
  it("states the review limits of the API", () => {
    const pricing = readFileSync(`${root}apps/web/src/pages/pricing.astro`, "utf8");
    const api = readFileSync(`${root}crates/api/src/handlers/code.rs`, "utf8");
    expect(api).toContain("Guests get 1 and accounts 3 graded sessions per UTC day");
    expect(pricing).toContain('"1 a day", "3 a day"');
  });
});
