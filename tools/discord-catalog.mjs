// Writes the lessons, labs and daily estimates that the Discord commands and the oEmbed API use.
// `--check` fails when the files are older than the content.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { questionOfDay, shiftDay } from "../packages/study/src/estimate/index.ts";
import { readStudy } from "../packages/study/src/load.ts";

const root = new URL("..", import.meta.url).pathname;
const folder = `${root}crates/common/src/discord`;
const labs = `${root}apps/web/src/features/labs`;
const first = "2026-12-29";
const days = 760;

const field = (source, name, file) => {
  const found = source.match(new RegExp(`\\b${name}:\\s*("(?:[^"\\\\]|\\\\.)*")`, "u"));
  if (!found) throw new Error(`${file}: add a plain string for ${name}.`);
  return JSON.parse(found[1]);
};
const readLabs = readdirSync(labs, { withFileTypes: true })
  .filter((entry) => entry.isDirectory() && entry.name !== "kit")
  .map((entry) => {
    const file = `${labs}/${entry.name}/meta.ts`;
    const source = readFileSync(file, "utf8");
    const read = (name) => field(source, name, file);
    const height = source.match(/\bheight:\s*\[(\d+),\s*(\d+)\]/u);
    if (!height) throw new Error(`${file}: add two plain numbers for height.`);
    return {
      page: { id: read("id"), title: read("title"), summary: read("goal") },
      height: [Number(height[1]), Number(height[2])],
    };
  })
  .sort((a, b) => a.page.id.localeCompare(b.page.id, "en"));
const catalog = {
  lessons: readStudy(`${root}packages/content/study`).lessons.map(({ id, title, summary }) => ({
    id,
    title,
    summary,
  })),
  labs: readLabs.map(({ page }) => page),
  labHeights: Object.fromEntries(readLabs.map(({ page, height }) => [page.id, height])),
};
const estimates = Array.from({ length: days }, (_, index) => {
  const { lesson, prompt, unit, assumption, why, given, answer, steps } = questionOfDay(
    shiftDay(first, index),
  );
  return { lesson, prompt, unit, assumption, why, given, answer, steps };
});
const lines = (list) => `[\n${list.map((item) => JSON.stringify(item)).join(",\n")}\n]`;
const files = {
  "catalog.json": `{"lessons":${lines(catalog.lessons)},"labs":${lines(catalog.labs)},\n"labHeights":${JSON.stringify(catalog.labHeights)}}\n`,
  "estimates.json": `{"first":"${first}","days":${lines(estimates)}}\n`,
};
for (const [name, text] of Object.entries(files)) {
  const file = `${folder}/${name}`;
  if (!process.argv.includes("--check")) writeFileSync(file, text);
  else if (readFileSync(file, "utf8") !== text)
    throw new Error(`${file} is old. Run: node tools/discord-catalog.mjs`);
}
console.log(`${catalog.lessons.length} lessons, ${catalog.labs.length} labs, ${days} estimates`);
