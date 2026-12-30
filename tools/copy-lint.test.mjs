import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("./copy-lint.mjs", import.meta.url));

async function fixture(t) {
  const cwd = await mkdtemp(join(tmpdir(), "cogore-copy-check-"));
  t.after(() => rm(cwd, { recursive: true, force: true }));
  await writeFile(join(cwd, "copy.md"), "Save the board.\n");
  return {
    cwd,
    run(ci, terms, github = {}) {
      const env = { ...process.env, CI: ci };
      delete env.GITHUB_EVENT_NAME;
      Object.assign(env, github);
      if (terms === undefined) delete env.FORBIDDEN_TERMS;
      else env.FORBIDDEN_TERMS = terms;
      return spawnSync(process.execPath, [script], { cwd, env, encoding: "utf8" });
    },
  };
}

test("CI rejects a missing, empty or blank copy list", async (t) => {
  const input = await fixture(t);
  for (const ci of ["true", "1"])
    for (const terms of [undefined, "", " \n\t\r\n "]) {
      const result = input.run(ci, terms);
      assert.equal(result.status, 1, result.stderr);
      assert.match(result.stderr, /non-empty forbidden terms list in CI/);
      assert.doesNotMatch(result.stdout, /passed/);
    }
});

test("a pull request that gets no secret skips the list, another one does not", async (t) => {
  const input = await fixture(t);
  const file = join(input.cwd, "event.json");
  const run = async (head, login) => {
    await writeFile(file, JSON.stringify({ pull_request: { head, user: { login } } }));
    const github = { GITHUB_EVENT_NAME: "pull_request", GITHUB_EVENT_PATH: file };
    return input.run("true", undefined, github).status;
  };
  assert.equal(await run({ repo: { fork: true } }, "someone"), 0);
  assert.equal(await run({ repo: null }, "someone"), 0);
  assert.equal(await run({ repo: { fork: false } }, "dependabot[bot]"), 0);
  assert.equal(await run({ repo: { fork: false } }, "someone"), 1);
});

test("local copy checks allow an empty list", async (t) => {
  const input = await fixture(t);
  for (const ci of ["", "false"]) {
    const result = input.run(ci, undefined);
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /Copy checks passed/);
  }
});

test("CI checks each configured term without printing the term", async (t) => {
  const input = await fixture(t);
  const terms = " fixture prohibited phrase \r\n another fixture phrase \n";
  assert.equal(input.run("true", terms).status, 0);
  await writeFile(join(input.cwd, "copy.md"), "ANOTHER FIXTURE PHRASE\n");
  const result = input.run("true", terms);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /copy.md: forbidden term/);
  assert.doesNotMatch(result.stdout + result.stderr, /another fixture phrase/i);
});

test("copy punctuation is still checked with a valid CI list", async (t) => {
  const input = await fixture(t);
  await writeFile(join(input.cwd, "copy.md"), `Save ${String.fromCodePoint(0x2014)} board.\n`);
  const result = input.run("true", "fixture prohibited phrase");
  assert.equal(result.status, 1);
  assert.match(result.stderr, /copy.md: em dash/);
});

test("only the blog schema line can retain an em dash in a cited title", async (t) => {
  const input = await fixture(t);
  const dir = join(input.cwd, "apps/web/src/content/blog");
  await mkdir(dir, { recursive: true });
  const blog = join(dir, "post.md");
  const name = `Source ${String.fromCodePoint(0x2014)} citation`;
  const schema = `schema_json: ${JSON.stringify({ name })}`;
  const valid = ["---", schema, "---", "Article"].join("\r\n");
  await writeFile(blog, valid);
  assert.equal(input.run("true", "unrelated").status, 0);
  assert.match(input.run("true", "citation").stderr, /post.md: forbidden term/);
  for (const text of [`${valid}\n${schema}`, valid.replace("schema_json:", "title:"), schema]) {
    await writeFile(blog, text);
    assert.match(input.run("true", "unrelated").stderr, /post.md: em dash/);
  }
  await writeFile(join(input.cwd, "copy.md"), valid);
  assert.match(input.run("true", "unrelated").stderr, /copy.md: em dash/);
});
