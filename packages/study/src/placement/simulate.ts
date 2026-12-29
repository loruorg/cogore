import type { Lesson, Question } from "../lesson/schema.ts";
import { orderGraph, random } from "./belief.ts";
import { type PlacementLesson, startPlacement } from "./placement.ts";
import type { Outcome } from "./rates.ts";

/** Simulated learners for the tests of the skip test. Not in any page. */
export type Learner =
  | "novice"
  | "uneven expert"
  | "full expert"
  | "random guesser"
  | "careless expert";

/** A graph with the shape of the syllabus: tracks that build on earlier lessons. */
export function makeGraph(size: number, seed: number, perTrack = 11): PlacementLesson[] {
  const next = random(seed);
  const pick = (max: number) => Math.floor(next() * max);
  const lessons: PlacementLesson[] = [];
  const kinds: Question["kind"][] = [
    "choice",
    "choice",
    "choice",
    "number",
    "number",
    "multi",
    "order",
  ];
  const depths: Lesson["depth"][] = [
    "foundation",
    "core",
    "core",
    "advanced",
    "advanced",
    "frontier",
  ];
  for (let i = 0; i < size; i++) {
    const track = Math.floor(i / perTrack);
    const inTrack = i % perTrack;
    const requires = new Set<number>();
    if (inTrack) {
      requires.add(i - 1 - pick(Math.min(inTrack, 4)));
      if (next() < 0.5) requires.add(i - 1 - pick(inTrack));
    }
    if (track && next() < (inTrack ? 0.35 : 0.9)) requires.add(pick(track * perTrack));
    lessons.push({
      id: `l${i}`,
      track: `t${track}`,
      depth: depths[Math.min(5, Math.floor((inTrack / perTrack) * 5) + pick(2))] as Lesson["depth"],
      requires: [...requires].map((at) => `l${at}`),
      questions: Array.from({ length: 7 + pick(4) }, (_, q) => ({
        id: `q${q}`,
        kind: kinds[pick(kinds.length)] as Question["kind"],
        difficulty: (1 + pick(3)) as 1 | 2 | 3,
      })),
    });
  }
  return lessons;
}

/**
 * What a learner knows. Real people have holes: some of a strong track is missing, and some
 * lessons are known without a prerequisite. The engine does not know these rates.
 */
export function knowledge(lessons: readonly PlacementLesson[], who: Learner, seed: number) {
  const next = random(seed);
  const known = new Set<string>();
  if (who === "random guesser") return known;
  const { order } = orderGraph(lessons);
  const strong = new Map<string, number>();
  for (const lesson of order) {
    if (!strong.has(lesson.track)) strong.set(lesson.track, next() < 0.55 ? 0.96 : 0.2);
    const ready = lesson.requires.every((id) => known.has(id) || !order.some((l) => l.id === id));
    const chance =
      who === "novice"
        ? lesson.depth === "foundation"
          ? 0.3
          : 0.05
        : who === "uneven expert"
          ? (strong.get(lesson.track) as number)
          : 1;
    const all = who === "full expert" || who === "careless expert";
    // An uneven expert learned much on the job, without the lessons that come before.
    const gap = who === "uneven expert" && chance > 0.5 ? 0.45 : 0.03;
    if (all || (next() < chance && (ready || next() < gap))) known.add(lesson.id);
  }
  return known;
}

/** Real rates differ from the ones that the engine assumes, so the simulation has its own. */
const luck = { choice: 0.36, multi: 0.12, number: 0.05, order: 0.15 } as const;
const chanceOnly = { choice: 0.27, multi: 0.04, number: 0.005, order: 0.04 } as const;
function outcome(
  who: Learner,
  knows: boolean,
  kind: Question["kind"],
  difficulty: number,
  next: () => number,
): Outcome {
  if (who === "random guesser") return next() < chanceOnly[kind] ? "right" : "wrong";
  if (knows) {
    const slip = who === "careless expert" ? 0.12 + 0.06 * difficulty : 0.03 + 0.04 * difficulty;
    return next() < slip ? "wrong" : "right";
  }
  if (next() < 0.25) return "unsure";
  return next() < luck[kind] ? "right" : "wrong";
}

export interface Trial {
  asked: number;
  /** Shares of all lessons under test. */
  wrong: number;
  missed: number;
  skipped: number;
}
export function trial(
  lessons: readonly PlacementLesson[],
  who: Learner,
  seed: number,
  scope: readonly PlacementLesson[] = lessons,
): Trial {
  const next = random(seed * 7919 + 13);
  const known = knowledge(lessons, who, seed);
  const test = startPlacement({ lessons: scope, graph: lessons, seed });
  while (test.next) {
    const { lesson, question } = test.next;
    const item = scope
      .find((entry) => entry.id === lesson)
      ?.questions.find((entry) => entry.id === question);
    if (!item) throw new Error(`No question ${lesson}/${question}`);
    test.answer({
      lesson,
      question,
      outcome: outcome(who, known.has(lesson), item.kind, item.difficulty, next),
    });
  }
  let wrong = 0,
    missed = 0,
    skipped = 0;
  for (const { id, verdict } of test.verdicts()) {
    if (verdict === "skip") {
      skipped++;
      if (!known.has(id)) wrong++;
    } else if (known.has(id)) missed++;
  }
  const n = scope.length;
  return { asked: test.asked, wrong: wrong / n, missed: missed / n, skipped: skipped / n };
}
export function trials(
  count: number,
  who: Learner,
  graph: (seed: number) => readonly PlacementLesson[],
  scope: (seed: number) => readonly PlacementLesson[] = graph,
) {
  const all = Array.from({ length: count }, (_, i) =>
    trial(graph(i + 1), who, i + 1, scope(i + 1)),
  );
  const mean = (key: keyof Trial) => all.reduce((sum, item) => sum + item[key], 0) / count;
  const asked = all.map((item) => item.asked).sort((a, b) => a - b);
  return {
    wrong: mean("wrong"),
    missed: mean("missed"),
    skipped: mean("skipped"),
    asked: mean("asked"),
    shortest: asked[0] as number,
    longest: asked.at(-1) as number,
  };
}
