import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import init from "sql.js";
import { exportPackage } from "./export.ts";
import { importPackage } from "./import.ts";

const folder = process.argv[2];
const sql = await init();
const note = {
  key: "lesson:one/a",
  deck: ["Topic", "Unit"],
  tags: ["math"],
  front: "What is $n^2$?",
  back: "`n*n`",
  why: "Multiply twice.",
  lesson: "one",
};
for (const kind of ["legacy", "current"]) {
  for (const ext of ["apkg", "colpkg"]) {
    const { cards, omitted } = importPackage(sql, readFileSync(join(folder, `${kind}.${ext}`)));
    assert.equal(omitted, 0);
    assert.equal(cards.length, 1);
    const [card] = cards;
    assert.equal(card.front, "Real deck");
    assert.equal(card.back, "Answer");
    assert.deepEqual(card.tags, ["more", "test"]);
    assert.equal(card.images.length, 1);
    assert.equal(card.schedule.days, 14);
    const daysUntilReview = (Date.parse(card.schedule.due) - Date.now()) / 86_400_000;
    assert.ok(Math.abs(daysUntilReview - 6) < 1);
    assert.equal(card.schedule.reps, 5);
    assert.equal(card.schedule.lapses, 1);
    if (kind === "current" && ext === "apkg") note.images = card.images;
  }
}
for (const index of [1, 2]) {
  const data = await exportPackage(
    sql,
    [note, { ...note, key: "lesson:two/b", deck: ["Topic", "Second"], back: `Answer ${index}` }],
    Date.now() + 10000 * index,
  );
  writeFileSync(join(folder, `output${index}.apkg`), data);
}
