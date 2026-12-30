import type { Lesson, ResolvedCourse, ResolvedPath, ResolvedStep } from "@cogore/study";
import type { Estimate } from "@cogore/study/placement";
import {
  longest,
  type PlacementAnswer,
  type PlacementLesson,
  type PlacementSetup,
  shortest,
  type Verdict,
} from "@cogore/study/placement";
import type { Graph } from "../review/content";

/** The part of a path that the test page sends to the browser. */
export interface TestPath {
  course?: boolean;
  id: string;
  title: string;
  modules: { id: string; title: string; steps: ResolvedStep[] }[];
  entry?: Scope["modules"];
}

/** A shared prerequisite belongs to the first course that uses it. It earns no path steps. */
export function entryModules(
  path: Pick<TestPath, "modules">,
  catalog: ReadonlyMap<string, Pick<Lesson, "title" | "minutes" | "requires">>,
): Scope["modules"] {
  const included = new Set(
    path.modules.flatMap(({ steps }) =>
      steps.flatMap((step) => (step.kind === "lesson" ? [step.id] : [])),
    ),
  );
  return path.modules.flatMap(({ id, title, steps }) => {
    const lessons: ResolvedStep[] = [];
    for (const step of steps) {
      if (step.kind !== "lesson") continue;
      for (const before of catalog.get(step.id)?.requires ?? []) {
        if (included.has(before)) continue;
        const lesson = catalog.get(before);
        if (!lesson) continue;
        included.add(before);
        lessons.push({
          kind: "lesson",
          id: before,
          title: lesson.title,
          minutes: lesson.minutes,
          href: `/lessons/${before}`,
        });
      }
    }
    return lessons.length ? [{ id, title, lessons }] : [];
  });
}
export const testPath = (item: ResolvedPath | ResolvedCourse): TestPath => ({
  id: item.id,
  title: item.title,
  course: "audience" in item,
  modules: item.modules.map((module) => ({
    id: module.id,
    title: module.title,
    steps: module.steps.map(({ kind, id, title, minutes, href }) => ({
      kind,
      id,
      title,
      minutes,
      href,
    })),
  })),
});

const entryChecks = new Map<string, PlacementSetup["opening"]>([
  [
    "research-engineer",
    [
      { lesson: "tokens-to-logits", question: "first-difference" },
      { lesson: "attention-math", question: "weighted" },
      { lesson: "supervised-fine-tuning", question: "missing-end" },
    ],
  ],
  [
    "training-infrastructure",
    [
      { lesson: "next-token-loss", question: "order-of-reduce" },
      { lesson: "deterministic-data-loading", question: "buffer" },
      { lesson: "adamw", question: "moment-bytes" },
    ],
  ],
]);

/** What one test covers: a path, its prerequisites, one module or one lesson. */
export interface Scope {
  /** The key of the saved test. */
  key: string;
  title: string;
  kind: "path" | "module" | "lesson" | "entry";
  opening?: PlacementSetup["opening"];
  modules: { id: string; title: string; lessons: ResolvedStep[] }[];
}
export function scopeOf(
  path: TestPath,
  query: URLSearchParams,
  catalog?: readonly Pick<Graph["lessons"][number], "id" | "title" | "minutes">[],
): Scope {
  const key = `${path.course ? "course" : "path"}/${path.id}`;
  const all = path.modules.map(({ id, title, steps }) => ({
    id,
    title,
    lessons: steps.filter((step) => step.kind === "lesson"),
  }));
  const modules = all.filter((module) => module.lessons.length);
  const lesson = query.get("lesson");
  for (const module of modules) {
    const found = module.lessons.find((step) => step.id === lesson);
    if (found)
      return {
        key: `lesson/${found.id}`,
        title: found.title,
        kind: "lesson",
        modules: [{ ...module, lessons: [found] }],
      };
  }
  // A bookmarked lesson can move to another course without changing its test or progress key.
  const moved = lesson && catalog?.find((item) => item.id === lesson);
  if (moved) {
    const { id, title, minutes } = moved;
    const step: ResolvedStep = { kind: "lesson", id, title, minutes, href: `/lessons/${id}` };
    return {
      key: `lesson/${id}`,
      title,
      kind: "lesson",
      modules: [{ id, title, lessons: [step] }],
    };
  }
  const module = all.find((entry) => entry.id === query.get("module"));
  if (module)
    return {
      key: `${key}/${module.id}`,
      title: module.title,
      kind: "module",
      modules: module.lessons.length ? [module] : [],
    };
  if (!path.course && query.get("entry") === "1" && path.entry?.length)
    return {
      key: `${key}/entry`,
      kind: "entry",
      title: path.title,
      modules: path.entry,
      opening: entryChecks.get(path.id),
    };
  return { key, title: path.title, kind: "path", modules };
}

export function trailMessage(right: boolean, count: number) {
  if (count === 0) return right ? "placement.trailRightOnly" : "placement.trailWrongOnly";
  if (count === 1) return right ? "placement.trailRightOne" : "placement.trailWrongOne";
  return right ? "placement.trailRight" : "placement.trailWrong";
}

/** A test on this device. The answers are enough to go on after a reload. */
export interface SavedTest {
  seed: number;
  estimate?: Estimate;
  /** Lessons that were finished or skipped at the start. They are not asked. */
  known: string[];
  answers: PlacementAnswer[];
  /** Set when the result is saved. */
  result?: { skipped: Verdict[]; tested: number };
}

export function placementLessons(graph: Graph): PlacementLesson[] {
  return graph.lessons.map(({ id, track, depth, requires, questions }) => ({
    id,
    track,
    depth,
    requires,
    questions: questions.map(([question, kind, difficulty]) => ({
      id: question,
      kind,
      difficulty,
    })),
  }));
}
/** "12 to 30 questions": what the start screen promises. */
export function questionRange(lessons: number): { from: number; to: number } {
  const to = longest(lessons);
  return { from: Math.min(to, shortest(lessons)), to };
}

/**
 * How many steps of `requires` lie between a lesson and each other lesson. The picture uses
 * it, so an answer runs outward from the lesson that it is about.
 */
export function distances(
  from: string,
  lessons: readonly { id: string; requires: readonly string[] }[],
): Map<string, number> {
  const near = new Map<string, string[]>();
  const link = (a: string, b: string) => near.set(a, [...(near.get(a) ?? []), b]);
  for (const { id, requires } of lessons)
    for (const before of requires) {
      link(id, before);
      link(before, id);
    }
  const found = new Map([[from, 0]]);
  for (const [id, steps] of found)
    for (const next of near.get(id) ?? []) if (!found.has(next)) found.set(next, steps + 1);
  return found;
}
/** The lessons that need `from` (`up`) or that `from` needs (not `up`), at any depth. */
export function related(
  from: string,
  lessons: readonly { id: string; requires: readonly string[] }[],
  up: boolean,
): Set<string> {
  const byId = new Map(lessons.map((lesson) => [lesson.id, lesson.requires]));
  const found = new Set<string>();
  const next = (id: string) =>
    up
      ? lessons.filter(({ requires }) => requires.includes(id)).map((l) => l.id)
      : (byId.get(id) ?? []);
  const visit = (id: string) => {
    for (const other of next(id))
      if (!found.has(other)) {
        found.add(other);
        visit(other);
      }
  };
  visit(from);
  return found;
}
