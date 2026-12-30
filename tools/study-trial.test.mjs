import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { assign, report } from "./study-trial.mjs";

const ids = [
  "choose-a-checkpoint",
  "check-a-reasoning-gain",
  "find-the-lamp",
  "test-a-model-router",
  "recover-a-training-job",
];
const codes = ["P001", "P002", "P003", "P004"];
const groups = codes.map((code, i) => ({ code, group: i < 2 ? "baseline" : "new" }));
function score(code, id, day, decision, reason, seconds) {
  return { code, case: id, day, decision, reason, seconds };
}

test("assignment shuffles the codes and leaves each group within one participant", () => {
  const draws = [1, 0, 1, 1];
  const sizes = [];
  const assignments = assign(codes, (size) => {
    sizes.push(size);
    return draws.shift();
  });
  assert.deepEqual(sizes, [4, 3, 2, 2]);
  assert.deepEqual(assignments, [
    { code: "P003", group: "new" },
    { code: "P004", group: "baseline" },
    { code: "P001", group: "new" },
    { code: "P002", group: "baseline" },
  ]);
  assert.deepEqual(codes, ["P001", "P002", "P003", "P004"]);
  for (const first of [0, 1]) {
    const odd = assign(codes.slice(0, 3), () => first);
    assert.equal(odd.filter((row) => row.group === "new").length, 1 + first);
    assert.deepEqual(odd.map((row) => row.code).sort(), codes.slice(0, 3));
  }
});

test("missing cases and missing participants do not enter accuracy or time", () => {
  const result = report(groups, [
    score("P001", ids[0], 0, false, true, 45),
    score("P001", ids[0], 7, false, false, 9),
    score("P002", ids[0], 7, true, false, 101),
    score("P003", ids[0], 7, true, true, 40),
    ...ids.slice(1).map((id) => score("P003", id, 7, false, true, 20)),
  ]);
  assert.deepEqual(result.cohort, {
    baseline: { assigned: 2, noFollowUp: 0, partialFollowUp: 2, completeFollowUp: 0 },
    new: { assigned: 2, noFollowUp: 1, partialFollowUp: 0, completeFollowUp: 1 },
  });
  assert.deepEqual(Object.keys(result.cases), ids);
  for (const id of ids)
    assert.ok(existsSync(new URL(`../packages/content/study/cases/${id}.yaml`, import.meta.url)));
  const focus = result.cases[ids[0]];
  assert.equal(focus.day0.baseline.missing, 1);
  assert.equal(focus.day0.baseline.reasonRate, 1);
  assert.equal(focus.day0.new.decisionRate, null);
  assert.equal(focus.day0.newMinusBaseline.medianSeconds, null);
  assert.deepEqual(focus.day7.baseline, {
    recorded: 2,
    missing: 0,
    correctDecisions: 1,
    correctReasons: 0,
    decisionRate: 0.5,
    reasonRate: 0,
    medianSeconds: 55,
  });
  assert.deepEqual(focus.day7.newMinusBaseline, {
    decisionRate: 0.5,
    reasonRate: 1,
    medianSeconds: -15,
  });
  assert.equal(result.allCases.day7.baseline.missing, 8);
  assert.equal(result.allCases.day7.new.missing, 5);
  assert.equal(result.allCases.day7.new.medianSeconds, 20);
  assert.equal(result.allCases.day7.new.decisionRate, 0.2);
  assert.equal(result.allCases.day7.new.reasonRate, 1);
  assert.doesNotMatch(JSON.stringify(result), /P00[1-4]/);
});

test("an empty round has no measured rate, time or difference", () => {
  const result = report(groups, []);
  assert.equal(result.cohort.new.noFollowUp, 2);
  assert.equal(result.allCases.day7.baseline.missing, 10);
  assert.deepEqual(result.allCases.day7.newMinusBaseline, {
    decisionRate: null,
    reasonRate: null,
    medianSeconds: null,
  });
});

test("reject invalid rosters and scores without repeating the input", () => {
  for (const invalid of [null, [], ["P001"], ["P001", "P001"], ["P001", "someone"], [null, 3]])
    assert.throws(() => assign(invalid));
  assert.throws(() => report([groups[0], groups[0]], []), /duplicate/);
  assert.throws(() => report(groups.slice(0, 2), []), /differ by more/);
  assert.throws(() => report([{ code: "P001", group: "other" }, groups[1]], []), /group/);
  assert.throws(() => report(groups, null), /array of scores/);
  const original = score("P001", ids[0], 7, true, false, 5);
  for (const invalid of [
    { code: "P999" },
    { case: "other" },
    { day: 8 },
    { day: "7" },
    { seconds: -1 },
    { seconds: 2.4 },
    { seconds: 0 },
    { decision: 1 },
    { reason: "false" },
    { name: "someone" },
  ]) {
    assert.throws(() => report(groups, [{ ...original, ...invalid }]), /^Error: Score 1/);
  }
  assert.throws(() => report(groups, [original, { ...original, seconds: 50 }]), /repeats/);
});

test("the CLI reads local JSON, writes aggregates and hides invalid input", (t) => {
  const cwd = mkdtempSync(join(tmpdir(), "study-trial-"));
  t.after(() => rmSync(cwd, { recursive: true }));
  const tool = fileURLToPath(new URL("./study-trial.mjs", import.meta.url));
  const run = (...args) => spawnSync(process.execPath, [tool, ...args], { cwd, encoding: "utf8" });
  writeFileSync(join(cwd, "codes.json"), JSON.stringify(codes));
  const assignment = run("assign", "codes.json");
  assert.equal(assignment.status, 0, assignment.stderr);
  writeFileSync(join(cwd, "groups.json"), assignment.stdout);
  writeFileSync(join(cwd, "scores.json"), "[]");
  const result = run("report", "groups.json", "scores.json");
  assert.equal(result.status, 0, result.stderr);
  assert.equal(JSON.parse(result.stdout).cohort.new.assigned, 2);
  writeFileSync(join(cwd, "scores.json"), "someone");
  const invalid = run("report", "groups.json", "scores.json");
  assert.equal(invalid.status, 1);
  assert.equal(invalid.stdout, "");
  assert.match(invalid.stderr, /JSON syntax/);
  assert.doesNotMatch(invalid.stderr, /someone/);
});
