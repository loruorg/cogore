import { readStudy } from "../load.ts";
import { lessonIds } from "../path/catalog.ts";
import type { PlacementLesson } from "./placement.ts";
import { type Learner, trials } from "./simulate.ts";

/**
 * Measures the skip test on the real content: node measure-content.ts <path> <learner> [trials].
 * With no path it lists the paths.
 */
const [id, who, count = "24"] = process.argv.slice(2);
const study = readStudy();
const items = [...study.paths, ...study.courses];
const known = new Set(study.lessons.map((lesson) => lesson.id));
if (!id || !who)
  for (const path of items) {
    const lessons = lessonIds(path, study.courses);
    console.log(
      path.id,
      lessons.filter((lesson) => known.has(lesson)).length,
      "of",
      lessons.length,
    );
  }
else {
  const path = items.find((entry) => entry.id === id);
  if (!path) throw new Error(`Unknown path or course ${id}. Run without an ID to list them.`);
  const inPath = new Set(lessonIds(path, study.courses));
  const lessons: PlacementLesson[] = study.lessons;
  const scope = lessons.filter((lesson) => inPath.has(lesson.id));
  const result = trials(
    Number(count),
    who as Learner,
    () => lessons,
    () => scope,
  );
  const percent = (value: number) => `${(value * 100).toFixed(1)}%`.padStart(6);
  console.log(
    `${id.padEnd(24)} ${scope.length} lessons ${who.padEnd(15)} wrong ${percent(result.wrong)} missed ${percent(result.missed)} skipped ${percent(result.skipped)} questions ${result.asked.toFixed(1)} (${result.shortest} to ${result.longest})`,
  );
}
