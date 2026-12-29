import { readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { sourceLiterals } from "./i18n-source.mjs";

const args = process.argv.slice(2);
if (args.some((arg) => arg !== "--strict" && !arg.startsWith("--root=")))
  throw new Error("Unknown i18n check option.");
const root = path.resolve(args.find((arg) => arg.startsWith("--root="))?.slice(7) ?? ".");
const strict = args.includes("--strict");

const locales = ["en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr"];
const load = async (locale) =>
  JSON.parse(await readFile(path.join(root, `packages/i18n/messages/${locale}.json`), "utf8"));
const en = await load("en");
const failures = [];
const placeholders = (text) =>
  [...text.matchAll(/\{([a-zA-Z][a-zA-Z0-9_]*)[},]/g)]
    .map((x) => x[1])
    .sort()
    .join(",");
for (const locale of locales) {
  const messages = await load(locale);
  for (const key of new Set([...Object.keys(en), ...Object.keys(messages)])) {
    if (!(key in en) || typeof messages[key] !== "string" || !messages[key].trim()) {
      failures.push(`${locale}: missing or unknown ${key}`);
      continue;
    }
    if (placeholders(messages[key]) !== placeholders(en[key]))
      failures.push(`${locale}: placeholders differ for ${key}`);
    if (messages[key].includes(String.fromCodePoint(0x2014)))
      failures.push(`${locale}: em dash in ${key}`);
    // A translation is often a third longer than its English.
    const limit = locale === "en" ? 280 : 420;
    if (messages[key].length > limit)
      failures.push(`${locale}: string exceeds ${limit} characters: ${key}`);
  }
}
if (failures.length) {
  console.error(failures.join("\n"));
  process.exitCode = 1;
} else console.log(`UI message checks passed for ${locales.length} locales.`);

async function scan(directory) {
  let entries;
  try {
    entries = await readdir(directory, { withFileTypes: true });
  } catch (error) {
    if (error.code === "ENOENT") return [];
    throw error;
  }
  const found = [];
  for (const entry of entries) {
    const file = path.join(directory, entry.name);
    if (entry.isDirectory()) found.push(...(await scan(file)));
    else if (/\.(tsx|astro)$/.test(file) && !/\.test\./.test(file))
      found.push(...sourceLiterals(await readFile(file, "utf8"), path.relative(root, file)));
  }
  return found;
}
const literals = await scan(path.join(root, "apps/web/src"));
if (literals.length) {
  console.error(
    `${strict ? "Failed" : "Warning"}: ${literals.length} UI literals need catalog keys.`,
  );
  console.error(literals.join("\n"));
  if (strict) process.exitCode = 1;
} else console.log("No UI literals found in JSX or Astro text.");
