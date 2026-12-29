import { execFileSync } from "node:child_process";
import { appendFileSync, existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { LessonSchema } from "../../packages/study/src/lesson/schema.ts";
import { parseFile } from "../../packages/study/src/load.ts";
import { areas, changedPaths, lesson as lessonPath } from "./changes.mjs";

// GitHub renders the summary as Markdown. Keep lesson text out of markup and links.
const escapeMarkup = (value) =>
  value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

function lessonText(lesson) {
  return [
    lesson.title,
    lesson.summary,
    ...lesson.outcomes,
    ...lesson.sections.flatMap((s) => [s.title, s.text, s.code?.text, s.code?.output]),
    lesson.worked.problem,
    ...lesson.worked.steps,
    lesson.worked.answer,
    lesson.exercise.prompt,
    lesson.exercise.hint,
    lesson.exercise.solution,
    lesson.exercise.code?.text,
    lesson.exercise.code?.output,
    ...lesson.questions.flatMap((q) => [q.prompt, ...(q.choices ?? q.items ?? []), q.why]),
    ...lesson.cards.flatMap((card) => [card.front, card.back ?? card.note]),
    ...lesson.interview.flatMap((q) => [q.prompt, ...q.strong, ...q.weak, ...q.followUps]),
  ]
    .filter(Boolean)
    .join("\n\n");
}

export function preview(paths, head) {
  const source = `https://github.com/${head.repo.full_name}/blob/${head.sha}`;
  const summary = [];
  for (const page of areas(paths).pages.slice(0, 5)) {
    const [type, id] = page.split("/");
    if (type === "labs") {
      const photo = `apps/web/src/features/labs/${id}/preview.png`;
      if (existsSync(photo)) summary.push(`### ${id}`, `![${id}](${source}/${photo}?raw=true)`);
      continue;
    }
    const file = paths.find((name) => lessonPath.exec(name)?.[1] === id);
    const lesson = parseFile(LessonSchema, file);
    // Bound the combined output below the step summary limit, even for multibyte text.
    const text = escapeMarkup(lessonText(lesson)).slice(0, 46000);
    summary.push(`### [${id}](${source}/${file})`, `<pre>${text}</pre>`);
  }
  return summary.join("\n\n");
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const event = JSON.parse(readFileSync(process.env.GITHUB_EVENT_PATH, "utf8"));
  const paths = changedPaths().filter((file) => existsSync(file));
  const lessons = paths.filter((file) => lessonPath.test(file));
  if (lessons.length) {
    execFileSync(process.execPath, ["packages/study/src/lint.ts", "--code", ...lessons], {
      stdio: "inherit",
    });
  }
  const summary = preview(paths, event.pull_request.head);
  if (summary) appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary);
}
