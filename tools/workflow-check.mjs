/**
 * Workflow rules: every action is pinned by a full commit
 * SHA, no workflow uses pull_request_target, and every workflow sets its permissions.
 * actionlint runs in CI for the rest (check.yml, job workflows).
 *
 *   node tools/workflow-check.mjs [DIR]
 */
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const ROOT = fileURLToPath(new URL("../", import.meta.url));

export function checkWorkflow(name, text) {
  const failures = [];
  const lines = text.split("\n");
  lines.forEach((line, index) => {
    const uses = line.match(/^\s*(?:-\s+)?uses:\s*([^\s#]+)/);
    if (uses && !uses[1].startsWith("./") && !/@[0-9a-f]{40}$/.test(uses[1]))
      failures.push(`${name}:${index + 1}: ${uses[1]} is not pinned by a full commit SHA`);
  });
  // As an event key, a list item, or in a flow list such as `on: [push, pull_request_target]`.
  if (
    /^\s*(?:-\s*)?['"]?pull_request_target['"]?\s*(?::|$)/m.test(text) ||
    /^on:\s*\[[^\]]*\bpull_request_target\b/m.test(text)
  )
    failures.push(`${name}: pull_request_target is not allowed`);
  if (!/^permissions:/m.test(text)) failures.push(`${name}: no top-level permissions`);
  if (/^permissions:\s*write-all/m.test(text)) failures.push(`${name}: write-all permissions`);
  if (
    /\$\{\{\s*github\.event\.(?:pull_request\.(?:title|body|head\.ref)|head_commit\.message|comment\.body)/.test(
      text,
    )
  )
    failures.push(`${name}: untrusted event text in an expression`);
  return failures;
}

export function checkWorkflows(directory = path.join(ROOT, ".github/workflows")) {
  return readdirSync(directory)
    .filter((file) => /\.ya?ml$/.test(file))
    .flatMap((file) => checkWorkflow(file, readFileSync(path.join(directory, file), "utf8")));
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  const failures = checkWorkflows(process.argv[2]);
  for (const failure of failures) console.error(`FAIL ${failure}`);
  if (failures.length) process.exitCode = 1;
  else console.log("[workflow-check] all workflows pass.");
}
