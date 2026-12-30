import { readdir, readFile } from "node:fs/promises";
import path from "node:path";

const skip = new Set([
  "node_modules",
  ".git",
  "target",
  "dist",
  ".astro",
  ".turbo",
  ".local",
  "test-results",
  "playwright-report",
]);
const excluded = new Set(["pnpm-lock.yaml", "Cargo.lock"]);
const terms = (process.env.FORBIDDEN_TERMS ?? "")
  .split(/\r?\n/)
  .map((x) => x.trim())
  .filter(Boolean);
/** GitHub gives no secret to a pull request from a fork or from Dependabot. */
async function withoutSecrets() {
  if (process.env.GITHUB_EVENT_NAME !== "pull_request") return false;
  const event = JSON.parse(await readFile(process.env.GITHUB_EVENT_PATH, "utf8"));
  const { head, user } = event.pull_request;
  return head.repo?.fork !== false || user.login === "dependabot[bot]";
}
if (
  process.env.CI &&
  process.env.CI !== "false" &&
  terms.length === 0 &&
  !(await withoutSecrets())
) {
  console.error("Copy checks require a non-empty forbidden terms list in CI.");
  process.exit(1);
}
// A cited page title in a blog's structured data must retain its punctuation.
function hasEmDash(file, text) {
  const dash = String.fromCodePoint(0x2014);
  if (!text.includes(dash)) return false;
  if (
    path.dirname(file) !== path.join("apps", "web", "src", "content", "blog") ||
    !file.endsWith(".md")
  )
    return true;
  const lines = text.split(/\r?\n/);
  const end = lines.indexOf("---", 1);
  if (lines[0] !== "---" || end < 0) return true;
  return lines.some(
    (line, index) => line.includes(dash) && (index >= end || !line.startsWith("schema_json:")),
  );
}
const failures = [];
async function visit(dir) {
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    if (skip.has(entry.name) || excluded.has(entry.name) || entry.isSymbolicLink()) continue;
    const file = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      await visit(file);
      continue;
    }
    if (!/\.(?:ts|tsx|js|mjs|rs|json|css|astro|md|html|yaml|yml)$/.test(file)) continue;
    const text = await readFile(file, "utf8");
    if (hasEmDash(file, text)) failures.push(`${file}: em dash`);
    for (const term of terms)
      if (text.toLowerCase().includes(term.toLowerCase())) failures.push(`${file}: forbidden term`);
  }
}
await visit(".");
if (failures.length) {
  console.error(failures.join("\n"));
  process.exitCode = 1;
} else console.log("Copy checks passed.");
