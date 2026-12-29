import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import test from "node:test";
import { preview } from "./study.mjs";

const { parse } = createRequire(new URL("../../packages/study/package.json", import.meta.url))(
  "yaml",
);

test("the mistake form accepts the page, section and source link from Cogore", () => {
  const directory = new URL("../ISSUE_TEMPLATE/", import.meta.url);
  for (const name of readdirSync(directory).filter((name) => name.endsWith(".yml"))) {
    const form = parse(readFileSync(new URL(name, directory), "utf8"));
    if (name === "config.yml") {
      assert.equal(form.blank_issues_enabled, false);
      continue;
    }
    assert.ok(form.labels.length && form.body.some((input) => input.validations?.required));
    if (name === "content-mistake.yml") {
      const fields = Object.fromEntries(form.body.map((input) => [input.id, input]));
      assert.equal(fields.body.type, "textarea");
      assert.equal(fields.source.type, "input");
      assert.ok(!fields.source.validations?.required);
    }
  }
});

test("the study summary uses the submitted revision in a fork", () => {
  const sha = "a".repeat(40);
  const head = { repo: { full_name: "author/cogore" }, sha };
  const lesson = "packages/content/study/lessons/pretraining/adamw.yaml";
  const lab = "apps/web/src/features/labs/kv-pages";
  const summary = preview([lesson, `${lab}/model.ts`, `${lab}/style.css`], head);
  const source = `https://github.com/author/cogore/blob/${sha}`;
  assert.ok(summary.includes(`${source}/${lesson}`));
  assert.match(summary, /<pre>AdamW[\s\S]+<\/pre>/);
  assert.ok(summary.includes(`${source}/${lab}/preview.png?raw=true`));
  assert.equal(summary.match(/preview\.png/g)?.length, 1);
  assert.equal(preview(["CONTRIBUTING.md"], head), "");
});
