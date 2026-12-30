import { appendFileSync } from "node:fs";

const jobs = JSON.parse(process.argv[2]);
const study = jobs.changes.outputs.study === "true";
const pull = process.env.GITHUB_EVENT_NAME === "pull_request";
const manual = process.env.GITHUB_EVENT_NAME === "workflow_dispatch";
const commands = {
  changes: "node --test .github/scripts/*.test.mjs",
  lint: "pnpm check:migrations && pnpm lint && pnpm i18n:check && pnpm copy:lint && node tools/discord-catalog.mjs --check",
  study: "node packages/study/src/lint.ts --code",
  rust: "python3 tools/path-header-fields.py --check && cargo xtask check",
  packs: "pnpm run setup && pnpm sim:build && pnpm content:dev && pnpm train:build",
  web: "pnpm build && pnpm license:check && pnpm seo:check && pnpm route:check && pnpm test:smoke",
  tests: "pnpm build && pnpm challenges:check && pnpm typecheck && pnpm test",
  "api-fixtures": "Run the content build commands in check.yml under api-fixtures",
  "api-integration": "See the failed cargo command and service settings in check.yml",
  "e2e-hosts": "node .github/scripts/e2e-hosts.mjs build",
  "e2e-build": "pnpm test:e2e:services && node tools/e2e-build.mjs",
  e2e: "pnpm test:e2e:services && pnpm test:e2e",
  workflows: "actionlint && zizmor --offline --min-severity medium .github",
  security: "Run the failed scanner command in check.yml",
  "release-tools":
    "node --test tools/release.test.mjs infra/compose/config.test.mjs infra/postgres/test/backup.test.mjs",
  preview: "pnpm build:release --target staging",
};
const skip = new Set();
if (!manual) {
  skip.add("e2e-hosts");
  skip.add("e2e-build");
  skip.add("e2e");
}
if (!manual && !pull) skip.add("security");
if (!pull || study) skip.add("preview");
if (study) {
  for (const id of ["rust", "packs", "web", "tests", "api-fixtures", "api-integration"])
    skip.add(id);
}
const lines = ["| Job | Result | Local check |", "| --- | --- | --- |"];
for (const [id, { result }] of Object.entries(jobs)) {
  const ok = result === "success" || (result === "skipped" && skip.has(id));
  const command = commands[id] ?? "Open the failed step for the command";
  lines.push(`| ${id} | ${result} | ${ok ? "" : `\`${command}\``} |`);
  if (!ok) {
    console.error(`::error::${id} returned ${result}. ${command}`);
    process.exitCode = 1;
  }
}
appendFileSync(process.env.GITHUB_STEP_SUMMARY, lines.join("\n"));
