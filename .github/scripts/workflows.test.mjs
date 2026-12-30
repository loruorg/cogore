import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import {
  accountBatches,
  browserBatches,
  projects,
  queueProject,
  selectBrowserBatch,
} from "../../tools/e2e-batches.mjs";
import { triage } from "./triage.mjs";

const workflow = (name) =>
  readFileSync(new URL(`../workflows/${name}.yml`, import.meta.url), "utf8");
const template = readFileSync(new URL("../pull_request_template.md", import.meta.url), "utf8");

test("the agreement accepts the checked template and rejects missing consent", () => {
  const script = workflow("agreement").split("run: |\n")[1];
  const check = (body, login = "contributor") =>
    spawnSync("bash", ["-ec", script], {
      env: { PATH: process.env.PATH, GITHUB_EVENT_PATH: "-" },
      input: JSON.stringify({ pull_request: { body, user: { login } } }),
    }).status;
  assert.equal(check(template), 1);
  assert.equal(check(null), 1);
  assert.equal(check("- [x] Something else"), 1);
  assert.equal(check(template.replace("[ ]", "[x]")), 0);
  assert.equal(check(template.replace("[ ]", "[X]").replaceAll("\n", "\r\n")), 0);
  assert.equal(check(null, "dependabot[bot]"), 0);
  assert.doesNotMatch(workflow("agreement"), /checkout|secrets\./);
});

test("the write job can only read trusted scripts and API data", () => {
  const job = workflow("triage");
  assert.match(job, /ref: \$\{\{ github\.sha \}\}/);
  assert.match(job, /sparse-checkout: \.github\/scripts/);
  assert.doesNotMatch(job, /(?:artifact|cache)@|pull_request_target|secrets\.|contents: write/);
});

const sha = "a".repeat(40);
function processRun({ head = sha, source = 2, comments = [], conclusion = "success" } = {}) {
  const payload = {
    repository: { id: 1, full_name: "loruorg/cogore" },
    workflow_run: {
      event: "pull_request",
      head_sha: sha,
      head_repository: { id: 2 },
      id: 25,
      conclusion,
    },
  };
  const pr = {
    number: 3,
    state: "open",
    head: { sha: head, repo: { id: source } },
    base: { repo: { id: 1 } },
  };
  const writes = [];
  triage(payload, (path, ...args) => {
    if (args.includes("-X")) return writes.push([path, ...args]);
    if (path.startsWith("commits/")) return [[pr]];
    if (path.startsWith("pulls/3/files"))
      return [
        [{ filename: "packages/content/study/lessons/ml/test.yaml" }],
        [{ filename: "apps/web/src/features/labs/attention-microscope/meta.ts" }],
      ];
    if (path.startsWith("issues/3/comments")) return [comments];
    if (path === "pulls/3") return pr;
    throw Error(`Unexpected API call: ${path}`);
  });
  return writes;
}

test("labels a fork and updates only the bot's own preview", () => {
  const [labels, post] = processRun();
  assert.equal(labels[0], "issues/3/labels");
  assert.ok(labels.includes("labels[]=lessons") && labels.includes("labels[]=labs"));
  assert.equal(post[0], "issues/3/comments");
  assert.match(post.at(-1), /actions\/runs\/25/);
  assert.match(post.at(-1), /4321\/labs\/attention-microscope/);
  const comment = { id: 4, user: { login: "github-actions[bot]" }, body: post.at(-1).slice(5) };
  assert.equal(processRun({ comments: [comment] }).length, 1);
  assert.equal(
    processRun({ comments: [{ ...comment, body: `${comment.body}old` }] })[1][0],
    "issues/comments/4",
  );
  assert.equal(
    processRun({ comments: [{ ...comment, user: { login: "contributor" } }] })[1][0],
    post[0],
  );
  assert.equal(processRun({ conclusion: "failure" }).length, 1);
  assert.deepEqual(processRun({ head: "b".repeat(40) }), []);
  assert.deepEqual(processRun({ source: 9 }), []);
});

test("only the intended suites may be skipped", () => {
  const check = (study, results) =>
    spawnSync(
      process.execPath,
      [
        ".github/scripts/status.mjs",
        JSON.stringify({
          changes: { result: "success", outputs: { study: String(study) } },
          ...Object.fromEntries(Object.entries(results).map(([id, result]) => [id, { result }])),
        }),
      ],
      { env: { GITHUB_EVENT_NAME: "pull_request", GITHUB_STEP_SUMMARY: "/dev/null" } },
    );
  const skips = {
    rust: "skipped",
    "api-integration": "skipped",
    preview: "skipped",
    web: "skipped",
  };
  assert.equal(check(true, skips).status, 0);
  assert.equal(check(false, skips).status, 1);
  assert.equal(check(true, { study: "skipped" }).status, 1);
  assert.equal(check(true, { security: "cancelled" }).status, 1);
  const result = check(false, { web: "failure" });
  assert.equal(result.status, 1);
  assert.match(result.stderr.toString(), /pnpm build/);
});

test("each browser batch runs once and all page shards use the same build", () => {
  const job = workflow("check").split("\n  e2e:\n")[1].split("\n  security:\n")[0];
  const count = Number(job.match(/--shard="[^"]+\/(\d+)"/)?.[1]);
  assert.ok(count > 0);
  const groups = [...job.matchAll(/^          - ([a-z0-9 -]+)$/gm)].map((match) => match[1].split(" "));
  assert.ok(groups.length > 0 && groups.length <= 14);
  const jobs = groups.flat();
  const expected = [
    ...browserBatches.filter((name) => name !== "pages"),
    ...Array.from({ length: count }, (_, index) => `pages-${index + 1}`),
  ];
  assert.deepEqual(jobs.sort(), expected.sort());
  const files = ["auth.spec.ts", "share.spec.ts", "boards-auth.spec.ts"];
  const accounts = accountBatches(files);
  for (const project of projects) {
    const cases = accounts.filter((item) => item.project === project);
    assert.deepEqual(
      cases.flatMap((item) => item.files),
      files,
    );
    for (const item of cases) assert.ok(jobs.includes(item.group));
    assert.equal(queueProject([`--project=${project}`]), project);
    for (const suite of ["queue", "work-queue-v2", "work-queue-history"])
      assert.ok(jobs.includes(`${suite}-${project}`));
  }
  assert.throws(() => queueProject(["--project=unknown"]));
  const archive = workflow("check")
    .split("tar --zstd -cf browser.tar.zst")[1]
    .split("\n      -")[0];
  assert.ok(archive.includes(".local/bundle-sizes.json"));
  for (let index = 1; index <= count; index++) {
    const shard = `--shard=${index}/${count}`;
    assert.deepEqual(selectBrowserBatch(["--batch=pages", shard]), { group: "pages", shard });
  }
  for (const batch of browserBatches) {
    assert.equal(selectBrowserBatch([`--batch=${batch}`]).group, batch);
    if (batch !== "pages")
      assert.throws(() => selectBrowserBatch([`--batch=${batch}`, "--shard=1/2"]));
  }
  assert.throws(() => selectBrowserBatch(["--batch=pages", "--accounts-only"]));
  assert.throws(() => selectBrowserBatch(["--batch=unknown"]));
});

test("browser servers use the exact binaries from the build", (t) => {
  const cwd = mkdtempSync(join(tmpdir(), "cogore-hosts-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const folder = join(cwd, ".local/e2e-hosts");
  mkdirSync(folder, { recursive: true });
  const hashes = {};
  for (const name of ["report", "reminder", "daily", "duel_rewards", "notice"]) {
    writeFileSync(join(folder, `${name}_e2e`), name);
    hashes[name] = createHash("sha256").update(name).digest("hex");
  }
  writeFileSync(join(folder, "hashes.json"), JSON.stringify(hashes));
  const file = join(cwd, "output");
  const verify = () =>
    spawnSync(
      process.execPath,
      [fileURLToPath(new URL("./e2e-hosts.mjs", import.meta.url)), "verify"],
      { cwd, env: { GITHUB_ENV: file } },
    );
  assert.equal(verify().status, 0);
  const values = readFileSync(file, "utf8");
  for (const name of Object.keys(hashes))
    assert.ok(values.includes(`=.local/e2e-hosts/${name}_e2e\n`));
  assert.ok(values.includes("NOTICES_SOURCE_PROOF=.local/e2e-hosts/notice.json"));
  writeFileSync(join(folder, "notice_e2e"), "different");
  assert.equal(verify().status, 1);
  assert.equal(readFileSync(file, "utf8"), values);
});
