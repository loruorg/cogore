import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { areas, studyOnly } from "./changes.mjs";

const lesson = "packages/content/study/lessons/pretraining/adamw.yaml";

test("only study data can bypass native builds", () => {
  assert.equal(studyOnly([lesson]), true);
  assert.equal(studyOnly([lesson, "packages/content/study/paths/ml.yaml"]), true);
  assert.equal(studyOnly([]), false);
  for (const other of [
    "crates/cli/src/main.rs",
    ".github/workflows/check.yml",
    "packages/content/study/lessons/track/file.ts",
    "packages/content/levels/signal/signal-01.json",
    "packages/content/study/lessons/track/line\nbreak.yaml",
    "new-folder/example.yaml",
  ])
    assert.equal(studyOnly([lesson, other]), false, other);
});

test("labels are registered and preview paths contain only page IDs", () => {
  const { labels, pages } = areas([
    lesson,
    "apps/web/src/features/labs/bpe-merges/meta.ts",
    "apps/web/src/features/labs/bpe-merges/model.ts",
    "apps/web/src/features/labs/kit/styles.ts",
    "apps/web/src/features/labs/[link](https:)/meta.ts",
    "packages/i18n/messages/en.json",
    ".github/scripts/changes.mjs",
    "crates/api/src/main.rs",
  ]);
  assert.deepEqual(pages, ["lessons/adamw", "labs/bpe-merges"]);
  const registered = JSON.parse(readFileSync(new URL("./labels.json", import.meta.url), "utf8"));
  assert.deepEqual(labels.sort(), registered.map(({ name }) => name).sort());
});
