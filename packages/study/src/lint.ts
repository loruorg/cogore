import { execFile } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { availableParallelism, tmpdir } from "node:os";
import { join, relative, resolve } from "node:path";
import { evaluate } from "./lesson/arithmetic.ts";
import type { Code, Lesson } from "./lesson/schema.ts";
import { parseFile, type Study, studyFolder, studySources } from "./load.ts";
import { lessonIds, pathErrors } from "./path/catalog.ts";
import { TracksSchema } from "./path/schema.ts";
import { figureError } from "./session/figures.ts";

/**
 * Checks the study content: `node packages/study/src/lint.ts [--code] [file or folder...]`.
 * With names it reports only those files, but still reads everything for the links.
 * `--code` also runs each Python block that states its output, and the workshop solutions.
 */
const args = process.argv.slice(2);
const runCode = args.includes("--code");
const only = args.filter((arg) => !arg.startsWith("--")).map((arg) => resolve(arg));
const folder = studyFolder();
const root = resolve(folder, "../../..");
const failures = new Map<string, string[]>();
const fail = (file: string, message: string) =>
  failures.set(file, [...(failures.get(file) ?? []), message]);

const study: Study = { tracks: [], lessons: [], courses: [], paths: [], cases: [], workshops: [] };
const tracksFile = join(folder, "tracks.yaml");
try {
  study.tracks = parseFile(TracksSchema, tracksFile);
} catch (error) {
  fail(tracksFile, (error as Error).message);
}
for (const source of studySources(study, folder)) {
  try {
    source.read();
  } catch (error) {
    fail(source.file, (error as Error).message);
  }
}

const fileOf = {
  lesson: (lesson: Lesson) => join(folder, "lessons", lesson.track, `${lesson.id}.yaml`),
  course: (id: string) => join(folder, "courses", `${id}.yaml`),
  path: (id: string) => join(folder, "paths", `${id}.yaml`),
  case: (id: string) => join(folder, "cases", `${id}.yaml`),
  workshop: (id: string) => join(folder, "workshops", id, "workshop.yaml"),
};
const ids = (path: string, end = ".json") =>
  new Set(
    existsSync(join(root, path))
      ? readdirSync(join(root, path))
          .filter((name) => name.endsWith(end))
          .map((name) => name.slice(0, -end.length))
      : [],
  );
const levels = new Set(
  readdirSync(join(root, "packages/content/levels")).flatMap((world) => [
    ...ids(`packages/content/levels/${world}`),
  ]),
);
const known = {
  tracks: new Set(study.tracks.map((track) => track.id)),
  lessons: new Map(study.lessons.map((lesson) => [lesson.id, lesson])),
  workshops: new Set(study.workshops.map((item) => item.id)),
  cases: new Set(study.cases.map((item) => item.id)),
  concepts: ids("packages/content/text/en/concepts"),
  code: ids("packages/content/code"),
  labs: new Set(
    existsSync(join(root, "apps/web/src/features/labs"))
      ? readdirSync(join(root, "apps/web/src/features/labs"))
      : [],
  ),
};

/** Text that reads as filler, and characters the product never uses. */
const banned: [RegExp, string][] = [
  [/\u2014/u, "em dash"],
  [/\u2013/u, "en dash: use a hyphen or the word to"],
  [/[\u201c\u201d\u2018\u2019]/u, "curly quote"],
  [
    /\b(?:delve|crucial|pivotal|seamless(?:ly)?|leverag(?:e|es|ing)|game-chang\w+|landscape|testament|underscores?|showcas\w+|boasts?|let's|dive in(?:to)?|in this lesson|it is important to note|furthermore|moreover|additionally|supercharge|blazing)\b/iu,
    "stock word",
  ],
];
function words(file: string, value: unknown, path = ""): void {
  if (typeof value === "string") {
    for (const [pattern, name] of banned) {
      const hit = value.match(pattern);
      if (hit) fail(file, `${path}: ${name} (${hit[0]})`);
    }
    if ((value.match(/(?<!\\)\$/gu)?.length ?? 0) % 2 && !/(?:^|\.)(?:code|check)/u.test(path))
      fail(file, `${path}: odd number of $ signs; write money as "USD" or escape it as \\$`);
  } else if (Array.isArray(value))
    for (const [index, item] of value.entries()) words(file, item, `${path}.${index}`);
  else if (value && typeof value === "object")
    for (const [key, item] of Object.entries(value))
      if (path !== ".code" || key !== "text") words(file, item, `${path}.${key}`);
}
const near = (a: number, b: number, tolerance: number) =>
  Math.abs(a - b) <= Math.max(Math.abs(b) * Math.max(tolerance, 1e-9), 1e-12);
function proves(file: string, name: string, check: string, answer: number, tolerance: number) {
  try {
    const value = evaluate(check);
    if (!near(answer, value, Math.min(tolerance, 0.02)))
      fail(file, `${name}: the check gives ${value}, the answer is ${answer}`);
  } catch (error) {
    fail(file, `${name}: ${(error as Error).message}`);
  }
}
const unique = (file: string, name: string, list: readonly string[]) => {
  if (new Set(list).size !== list.length) fail(file, `${name}: repeated value`);
};

for (const lesson of study.lessons) {
  const file = fileOf.lesson(lesson);
  words(file, lesson);
  if (!known.tracks.has(lesson.track)) fail(file, `unknown track ${lesson.track}`);
  for (const id of lesson.requires)
    if (!known.lessons.has(id)) fail(file, `requires: unknown lesson ${id}`);
  for (const section of lesson.sections)
    if (section.lab && !known.labs.has(section.lab)) fail(file, `unknown lab ${section.lab}`);
  unique(
    file,
    "questions",
    lesson.questions.map((item) => item.id),
  );
  unique(
    file,
    "cards",
    lesson.cards.map((item) => item.id),
  );
  unique(
    file,
    "interview",
    lesson.interview.map((item) => item.id),
  );
  for (const id of lesson.related?.levels ?? [])
    if (!levels.has(id)) fail(file, `unknown level ${id}`);
  for (const id of lesson.related?.concepts ?? [])
    if (!known.concepts.has(id)) fail(file, `unknown concept ${id}`);
  for (const id of lesson.related?.code ?? [])
    if (!known.code.has(id)) fail(file, `unknown code problem ${id}`);
  if (!lesson.questions.some((item) => item.difficulty === 3))
    fail(file, "questions: none has difficulty 3");
  if (lesson.questions.filter((item) => item.difficulty >= 2).length < 4)
    fail(file, "questions: at least 4 must have difficulty 2 or 3");
  for (const item of lesson.questions) {
    const name = `questions.${item.id}`;
    const invalid = figureError(item);
    if (invalid) fail(file, `${name}.figure: ${invalid}`);
    if (item.kind === "number") proves(file, name, item.check, item.answer, item.tolerance);
    if (item.kind === "choice" || item.kind === "multi") {
      unique(file, name, item.choices);
      const right = item.kind === "choice" ? [item.answer] : item.answers;
      if (right.some((index) => index >= item.choices.length))
        fail(file, `${name}: no such choice`);
      unique(file, `${name}.answers`, right.map(String));
    }
    if (item.kind === "choice") {
      const lengths = item.choices.map((choice) => choice.length);
      const answer = lengths[item.answer] ?? 0;
      const others = lengths.filter((_, index) => index !== item.answer);
      if (answer > 60 && answer > 1.6 * Math.max(...others))
        fail(file, `${name}: the right choice is much longer than the others`);
    }
    if (item.kind === "order") unique(file, name, item.items);
  }
  const places = lesson.questions.flatMap((item) => (item.kind === "choice" ? [item.answer] : []));
  if (places.length >= 4 && new Set(places).size === 1)
    fail(file, "questions: every right choice has the same position");
  // A learner must not pass a skip test by choosing the longest line.
  const longest = lesson.questions.filter(
    (item) =>
      item.kind === "choice" &&
      item.choices.every(
        (choice, index) =>
          index === item.answer || choice.length < (item.choices[item.answer] ?? "").length,
      ),
  ).length;
  if (places.length >= 3 && longest > places.length / 2)
    fail(file, `questions: the right choice is the longest in ${longest} of ${places.length}`);
  for (const card of lesson.cards)
    if (card.kind === "cloze" && !/\{\{[^{}]+\}\}/u.test(card.front))
      fail(file, `cards.${card.id}: no {{hidden part}}`);
}
unique(
  tracksFile,
  "lesson ids",
  study.lessons.map((lesson) => lesson.id),
);

// A prerequisite cycle would lock every lesson on it.
const state = new Map<string, "open" | "done">();
function visit(id: string, trail: string[]) {
  const lesson = known.lessons.get(id);
  if (!lesson || state.get(id) === "done") return;
  if (state.get(id) === "open")
    return fail(fileOf.lesson(lesson), `cycle: ${[...trail, id].join(" > ")}`);
  state.set(id, "open");
  for (const next of lesson.requires) visit(next, [...trail, id]);
  state.set(id, "done");
}
for (const lesson of study.lessons) visit(lesson.id, []);

const used = new Set(
  study.paths.flatMap((path) =>
    path.sequence.flatMap((stage) => ("course" in stage ? [stage.course] : [])),
  ),
);
for (const item of [...study.paths, ...study.courses]) {
  const file = "sequence" in item ? fileOf.path(item.id) : fileOf.course(item.id);
  words(file, item);
  const ids = lessonIds(item, study.courses);
  for (const [index, id] of ids.entries())
    for (const need of known.lessons.get(id)?.requires ?? [])
      if (ids.indexOf(need) > index) fail(file, `${id} comes before its prerequisite ${need}`);
  if ("sequence" in item) {
    for (const error of pathErrors(item, study.courses, known.cases, known.workshops))
      fail(file, error);
    continue;
  }
  if (!used.has(item.id)) fail(file, "Add the course to a path.");
  if (ids.length < 2) fail(file, "A mixed test needs at least two lessons.");
  unique(
    file,
    "modules",
    item.modules.map((module) => module.id),
  );
  const seen = new Set<string>();
  for (const step of item.modules.flatMap((module) => module.steps)) {
    const [kind, id] = Object.entries(step)[0] as [string, string];
    if (seen.has(`${kind}:${id}`)) fail(file, `repeated step ${kind} ${id}`);
    seen.add(`${kind}:${id}`);
    const exists = {
      lesson: () => known.lessons.has(id),
      level: () => levels.has(id),
      code: () => known.code.has(id),
      workshop: () => known.workshops.has(id),
      case: () => known.cases.has(id),
      drill: () => existsSync(join(root, "packages/study/src/drill/bank", `${id}.ts`)),
    }[kind];
    if (!exists?.()) fail(file, `unknown ${kind} ${id}`);
  }
}
for (const item of study.cases) {
  const file = fileOf.case(item.id);
  words(file, item);
  for (const number of item.numbers)
    proves(file, `numbers.${number.label}`, number.check, number.value, 0.02);
  const weight = item.rubric.reduce((sum, row) => sum + row.weight, 0);
  if (!near(weight, 1, 0.001)) fail(file, `rubric: the weights add up to ${weight}`);
  const minutes = item.plan.reduce((sum, row) => sum + row.minutes, 0);
  if (minutes !== item.minutes)
    fail(file, `plan: the phases take ${minutes} of ${item.minutes} minutes`);
  for (const id of item.lessons) if (!known.lessons.has(id)) fail(file, `unknown lesson ${id}`);
  for (const section of item.walkthrough)
    if (section.lab && !known.labs.has(section.lab)) fail(file, `unknown lab ${section.lab}`);
}
for (const item of study.workshops) {
  const file = fileOf.workshop(item.id);
  // The VS Code extension lists the checks of a workshop from these two forms.
  if (!/^(?:@check\("| {4}def test_\w+\(self\))/mu.test(item.starter))
    fail(file, 'starter.py needs @check("name") functions or unittest methods');
  words(file, item);
  for (const id of item.lessons) if (!known.lessons.has(id)) fail(file, `unknown lesson ${id}`);
}

const wanted = (file: string) =>
  !only.length || only.some((name) => file === name || file.startsWith(`${name}/`));

/** Runs one Python program in an empty folder with a clean environment. */
function python(source: string, needs: readonly string[]) {
  const [command, before] = needs.length
    ? [
        "uv",
        ["run", "--no-project", "--quiet", ...needs.flatMap((name) => ["--with", name]), "python"],
      ]
    : ["python3", []];
  return new Promise<{ code: number; out: string; error: string }>((done) => {
    const child = execFile(
      command as string,
      [...(before as string[]), "-I", "-"],
      { cwd: tmpdir(), timeout: 60_000, maxBuffer: 4_000_000 },
      (error, out, stderr) => done({ code: error ? 1 : 0, out, error: stderr }),
    );
    child.stdin?.end(source);
  });
}
const tidy = (value: string) =>
  value
    .trim()
    .split("\n")
    .map((line) => line.trimEnd())
    .join("\n");
if (runCode) {
  const jobs: (() => Promise<void>)[] = [];
  for (const lesson of study.lessons) {
    const file = fileOf.lesson(lesson);
    const blocks: [string, Code | undefined][] = [
      ...lesson.sections.map((section, index): [string, Code | undefined] => [
        `sections.${index}`,
        section.code,
      ]),
      ["exercise", lesson.exercise.code],
    ];
    for (const [name, code] of blocks)
      if (wanted(file) && code?.lang === "python" && code.output !== undefined)
        jobs.push(async () => {
          const result = await python(code.text, code.needs ?? []);
          if (result.code) fail(file, `${name}.code: ${result.error.trim().split("\n").at(-1)}`);
          else if (tidy(result.out) !== tidy(code.output ?? ""))
            fail(file, `${name}.code prints:\n${tidy(result.out)}\n  not:\n${code.output}`);
        });
  }
  for (const item of study.workshops) {
    const file = fileOf.workshop(item.id);
    if (!wanted(file)) continue;
    jobs.push(async () => {
      const result = await python(item.solution, item.needs);
      if (result.code) fail(file, `solution.py fails: ${result.error.trim().split("\n").at(-1)}`);
    });
    jobs.push(async () => {
      const result = await python(item.starter, item.needs);
      if (!result.code) fail(file, "starter.py passes its own checks before any work");
    });
  }
  const work = jobs.values();
  await Promise.all(
    Array.from({ length: Math.min(12, availableParallelism()) }, async () => {
      for (const job of work) await job();
    }),
  );
  console.log(`Ran ${jobs.length} Python programs.`);
}

const shown = [...failures].filter(([file]) => wanted(file) || file === tracksFile);
for (const [file, messages] of shown)
  for (const message of messages) console.error(`${relative(root, file)}\n  ${message}`);
if (shown.length) process.exitCode = 1;
else
  console.log(
    `Study content passed: ${study.lessons.length} lessons, ${study.paths.length} paths, ${study.courses.length} courses, ${study.cases.length} cases, ${study.workshops.length} workshops.`,
  );
