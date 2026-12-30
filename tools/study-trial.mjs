import { randomInt } from "node:crypto";
import { readFile } from "node:fs/promises";

const cases = [
  "choose-a-checkpoint",
  "check-a-reasoning-gain",
  "find-the-lamp",
  "test-a-model-router",
  "recover-a-training-job",
];
const groups = ["baseline", "new"];

function validateCodes(codes) {
  if (!Array.isArray(codes) || codes.length < 2)
    throw new Error("Supply an array of at least two anonymous codes.");
  const seen = new Set();
  for (const [index, code] of codes.entries()) {
    if (typeof code !== "string" || !/^P[0-9]{3,8}$/.test(code))
      throw new Error(`Code ${index + 1} must start with P and contain 3 to 8 digits.`);
    if (seen.has(code)) throw new Error(`Remove the duplicate code at row ${index + 1}.`);
    seen.add(code);
  }
}

export function assign(codes, draw = randomInt) {
  validateCodes(codes);
  const shuffled = [...codes];
  for (let i = shuffled.length - 1; i > 0; i--) {
    const j = draw(i + 1);
    [shuffled[i], shuffled[j]] = [shuffled[j], shuffled[i]];
  }
  // For an odd cohort either group can receive the extra participant.
  const first = draw(2);
  return shuffled.map((code, i) => ({ code, group: groups[(i + first) % 2] }));
}

function exactFields(row, fields) {
  return (
    row !== null &&
    typeof row === "object" &&
    Object.keys(row).length === fields.length &&
    fields.every((field) => Object.hasOwn(row, field))
  );
}

function participants(assignments) {
  if (!Array.isArray(assignments)) throw new Error("Supply the array from the assign command.");
  const members = new Map();
  const codes = assignments.map((row, index) => {
    if (!exactFields(row, ["code", "group"]) || !groups.includes(row.group))
      throw new Error(`Assignment ${index + 1} needs a code and a baseline or new group.`);
    members.set(row.code, { group: row.group, followUps: 0 });
    return row.code;
  });
  validateCodes(codes);
  const baseline = assignments.filter((row) => row.group === "baseline").length;
  if (Math.abs(2 * baseline - assignments.length) > 1)
    throw new Error("Groups differ by more than one participant. Use the original assignments.");
  return members;
}

function stats(records, expected) {
  const count = records.length;
  const decisions = records.filter((record) => record.decision).length;
  const reasons = records.filter((record) => record.reason).length;
  const times = records.map((record) => record.seconds).sort((a, b) => a - b);
  const middle = Math.floor(count / 2);
  return {
    recorded: count,
    missing: expected - count,
    correctDecisions: decisions,
    correctReasons: reasons,
    decisionRate: count ? decisions / count : null,
    reasonRate: count ? reasons / count : null,
    medianSeconds: count ? (times[middle] + times[Math.floor((count - 1) / 2)]) / 2 : null,
  };
}

function compare(records, cohort, caseCount) {
  function round(day) {
    function groupStats(group) {
      const scored = records.filter((row) => row.group === group && row.day === day);
      return stats(scored, cohort[group].assigned * caseCount);
    }
    const baseline = groupStats("baseline");
    const current = groupStats("new");
    const difference = (key) =>
      current[key] === null || baseline[key] === null ? null : current[key] - baseline[key];
    return {
      baseline,
      new: current,
      newMinusBaseline: {
        decisionRate: difference("decisionRate"),
        reasonRate: difference("reasonRate"),
        medianSeconds: difference("medianSeconds"),
      },
    };
  }
  return { day0: round(0), day7: round(7) };
}

export function report(assignments, scores) {
  const members = participants(assignments);
  if (!Array.isArray(scores)) throw new Error("Supply an array of scores. Omit missing scores.");
  const seen = new Set();
  const records = scores.map((row, index) => {
    const label = `Score ${index + 1}`;
    if (!exactFields(row, ["code", "case", "day", "decision", "reason", "seconds"]))
      throw new Error(`${label} needs only code, case, day, decision, reason and seconds.`);
    const member = members.get(row.code);
    if (!member) throw new Error(`${label} needs a code in the original assignments.`);
    if (!cases.includes(row.case)) throw new Error(`${label} needs a trial case ID from --help.`);
    if (row.day !== 0 && row.day !== 7) throw new Error(`${label} must use day 0 or 7.`);
    if (typeof row.decision !== "boolean" || typeof row.reason !== "boolean")
      throw new Error(`${label} needs true or false for decision and reason.`);
    if (!Number.isSafeInteger(row.seconds) || row.seconds < 1)
      throw new Error(`${label} needs a positive whole number of seconds.`);
    const key = `${row.code}/${row.case}/${row.day}`;
    if (seen.has(key)) throw new Error(`${label} repeats a code, case and day. Keep one result.`);
    seen.add(key);
    if (row.day === 7) member.followUps++;
    return { ...row, group: member.group };
  });

  // A participant can complete some cases and miss the rest.
  const cohort = Object.fromEntries(
    groups.map((group) => {
      const assigned = [...members.values()].filter((member) => member.group === group);
      const none = assigned.filter((member) => member.followUps === 0).length;
      const all = assigned.filter((member) => member.followUps === cases.length).length;
      return [
        group,
        {
          assigned: assigned.length,
          noFollowUp: none,
          partialFollowUp: assigned.length - none - all,
          completeFollowUp: all,
        },
      ];
    }),
  );
  return {
    cohort,
    allCases: compare(records, cohort, cases.length),
    cases: Object.fromEntries(
      cases.map((id) => [
        id,
        compare(
          records.filter((row) => row.case === id),
          cohort,
          1,
        ),
      ]),
    ),
  };
}

const help = `node tools/study-trial.mjs assign codes.json > groups.json
node tools/study-trial.mjs report groups.json scores.json > report.json

Use anonymous codes such as ["P001","P002"]. Save the assignments once.
Give both groups all five cases. Change one condition in each case on day 7.
Use a JSON array of scores. Omit missing attempts. Do not include names or notes.
[{"code":"P001","case":"find-the-lamp","day":7,"decision":true,"reason":false,"seconds":90}]

Use day 0 or 7. Score the decision and the reason separately.
Rates and median times include recorded attempts only. Each case counts once per participant per day.
Rates range from 0 to 1. A null value means that no estimate is available.

Case IDs
${cases.join("\n")}`;

async function input(file, label) {
  try {
    return JSON.parse(await readFile(file, "utf8"));
  } catch {
    throw new Error(`Cannot read ${label}. Check the local file and its JSON syntax.`);
  }
}

if (import.meta.main) {
  const [command, first, second, ...extra] = process.argv.slice(2);
  try {
    if (command === "--help" && !first) console.log(help);
    else if (command === "assign" && first && second === undefined)
      console.log(JSON.stringify(assign(await input(first, "codes")), null, 2));
    else if (command === "report" && first && second && !extra.length) {
      const [assignments, scores] = await Promise.all([
        input(first, "assignments"),
        input(second, "scores"),
      ]);
      console.log(JSON.stringify(report(assignments, scores), null, 2));
    } else throw new Error("Invalid arguments. Run node tools/study-trial.mjs --help.");
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
