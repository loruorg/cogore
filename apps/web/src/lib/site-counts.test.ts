import { existsSync, readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { llmsDocument } from "./routes";
import type { SiteCounts } from "./site-counts";
import pages from "./site-pages.json";

vi.mock("./challenge-seo-build", () => ({ publishedChallengeRoutes: () => [] }));

const root = fileURLToPath(new URL("../../../../", import.meta.url));
const read = (file: string) => readFileSync(root + file, "utf8");
const list = (folder: string, pattern: RegExp) =>
  readdirSync(root + folder, { recursive: true, encoding: "utf8" }).filter((file) =>
    pattern.test(file),
  );

/** The counts from the source files, with no build. */
const levelFiles = list("packages/content/levels", /(?:^|\/)[a-z]+-\d+\.json$/u);
const bosses = list("packages/content/core", /^boss-[a-z]+\.json$/u);
const study = (folder: string, pattern = /^[^/]+\.yaml$/u) =>
  list(`packages/content/study/${folder}`, pattern).length;
const source: SiteCounts = {
  levels: levelFiles.length + bosses.length,
  worlds: new Set(levelFiles.map((file) => file.split("/")[0])).size,
  lessons: study("lessons", /\.yaml$/u),
  paths: study("paths"),
  courses: study("courses"),
  labs: list("apps/web/src/features/labs", /^[^/]+\/meta\.ts$/u).length,
  cases: study("cases"),
  drills: list("packages/study/src/drill/bank", /\.ts$/u).length,
  languages: list("packages/i18n/messages", /\.json$/u).length,
};

const words = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
words.push("eleven", "twelve", "thirteen", "fourteen", "fifteen");
const nouns: Record<string, keyof SiteCounts> = {
  levels: "levels",
  worlds: "worlds",
  lessons: "lessons",
  paths: "paths",
  courses: "courses",
  labs: "labs",
  "interview cases": "cases",
  drills: "drills",
  languages: "languages",
};
/** Each total that a text states: "306 board levels", "Twelve paths". */
function stated(text: string): { phrase: string; key: keyof SiteCounts; value: number }[] {
  const pattern =
    /\b(\d[\d,]*|[A-Za-z]+) (?:(?:interactive|live|board|learning|number|free) )?(levels|worlds|lessons|paths|courses|labs|interview cases|drills|languages)\b/gu;
  return [...text.matchAll(pattern)].flatMap(([phrase, amount = "", noun = ""]) => {
    const value = /^\d/u.test(amount)
      ? Number(amount.replaceAll(",", ""))
      : words.indexOf(amount.toLowerCase()) + 1;
    const key = nouns[noun];
    return value && key ? [{ phrase, key, value }] : [];
  });
}
/** Goals and medals count what a learner did, not the site. */
const PARTS = /^game\.(?:quest|medal)\./u;

function wrong(text: string): string[] {
  return stated(text)
    .filter(({ key, value }) => value !== source[key])
    .map(({ phrase, key }) => `"${phrase}", but the content has ${source[key]}`);
}

describe("counts that the site states", () => {
  it("reads a total from a sentence", () => {
    expect(stated("It has 1,306 board levels in 18 worlds. Twelve paths.")).toEqual([
      { phrase: "1,306 board levels", key: "levels", value: 1306 },
      { phrase: "18 worlds", key: "worlds", value: 18 },
      { phrase: "Twelve paths", key: "paths", value: 12 },
    ]);
  });
  it("matches the README, and the README states the main totals", () => {
    const readme = read("README.md");
    expect(wrong(readme)).toEqual([]);
    const keys = stated(readme).map(({ key }) => key);
    expect(keys).toEqual(expect.arrayContaining(["levels", "worlds", "labs", "drills"]));
    expect(readme).toContain(`the interface is in ${source.languages} languages`);
  });
  it("matches the interface texts and the page descriptions", () => {
    const messages = JSON.parse(read("packages/i18n/messages/en.json")) as Record<string, string>;
    const found = Object.entries(messages)
      .filter(([key]) => !PARTS.test(key))
      .flatMap(([key, text]) => wrong(text).map((fault) => `${key}: ${fault}`));
    for (const page of Object.values(pages))
      found.push(...wrong(`${page.title}. ${page.description}`));
    expect(found).toEqual([]);
  });
  it("types no total in a page", () => {
    const files = list("apps/web/src/pages", /\.(?:astro|ts)$/u);
    expect(files.length).toBeGreaterThan(20);
    for (const file of files) expect(stated(read(`apps/web/src/pages/${file}`)), file).toEqual([]);
  });
});

const packs = `${root}apps/web/public/packs`;
// The packs exist after a content build, which `pnpm check` does before the tests.
describe.skipIf(!existsSync(`${packs}/manifest.json`))("counts of a build", () => {
  beforeAll(() => void vi.stubEnv("COGORE_CONTENT_PACKS_DIR", packs));
  afterAll(() => void vi.unstubAllEnvs());
  it("are the counts of the source", async () => {
    const { siteCounts } = await import("./site-counts");
    expect(siteCounts()).toEqual(source);
  }, 60_000);
  it("are in llms.txt", () => {
    const text = llmsDocument(source).split("## Pages")[0] ?? "";
    expect(wrong(text)).toEqual([]);
    expect(stated(text).map(({ key }) => key)).toEqual(
      expect.arrayContaining(["levels", "lessons", "labs", "paths", "courses", "drills", "cases"]),
    );
  }, 60_000);
});
