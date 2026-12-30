import type { SkipReason } from "../path/progress.ts";
import { Belief, type Estimate, type Graph, type LessonNode, orderGraph } from "./belief.ts";
import { evidence, type Outcome, type QuestionShape, ratesOf } from "./rates.ts";

export interface BankQuestion extends QuestionShape {
  id: string;
}
export interface PlacementLesson extends LessonNode {
  questions: readonly BankQuestion[];
}
export interface PlacementAnswer {
  lesson: string;
  question: string;
  outcome: Outcome;
}
type Prompt = Pick<PlacementAnswer, "lesson" | "question">;
export interface PlacementSetup {
  /** The lessons under test. */
  lessons: readonly PlacementLesson[];
  /** Every lesson, to follow `requires` through lessons that are not under test. */
  graph?: readonly LessonNode[];
  seed: number;
  estimate?: Estimate;
  /** Lessons that the learner has finished. They count as known and are not asked. */
  known?: readonly string[];
  /** Questions that the learner has seen, as `<lesson>/<question>`. They come last. */
  seen?: readonly string[];
  /** Check these skills before the adaptive test can infer them from other answers. */
  opening?: readonly Prompt[];
}
export interface Verdict {
  id: string;
  /** The probability that the learner knows the lesson. */
  chance: number;
  /** `unknown` counts as open when the test ends. */
  verdict: "skip" | "open" | "unknown";
  reason?: SkipReason;
}
export interface Placement {
  readonly asked: number;
  /** The question to ask now, or null when the test is over. */
  readonly next: Prompt | null;
  answer(answer: PlacementAnswer): void;
  verdicts(): Verdict[];
}

/** A lesson is skipped from this probability on. */
const skipAt = 0.9;
/** Below this a lesson stays open with no more questions. */
const openAt = 0.12;
const perLesson = 3;
/** What a finished lesson says about the learner. */
const finished = 3.5;
/** Expected bits below which one more question is not worth the time of the learner. */
const worth = 0.16;
/** The weight of "this answer can prove a skip" next to the bits. */
const proofWeight = 0.45;
/** A calculation takes longer than a choice, so it must tell more. */
const pace = { choice: 1, multi: 0.95, order: 0.95, number: 0.8 } as const;
/** 3 or 4 questions for one lesson, about 12 for a module, at most 30 for a path. */
export const longest = (lessons: number) =>
  Math.min(30, lessons === 1 ? 3 : Math.round(4 + lessons * 1.2));

/** Two answers can mislead, so a test does not end before this. */
export const shortest = (lessons: number) =>
  Math.min(12, lessons === 1 ? 2 : 3 + Math.round(lessons * 0.4));

/** Prerequisites inside the scope. An edge through a lesson outside it stays an edge. */
function scoped(lessons: readonly LessonNode[], graph: readonly LessonNode[]): LessonNode[] {
  const all = new Map([...graph, ...lessons].map((lesson) => [lesson.id, lesson]));
  const inside = new Set(lessons.map((lesson) => lesson.id));
  const near = (id: string, seen: Set<string>): string[] => {
    if (seen.has(id)) return [];
    seen.add(id);
    if (inside.has(id)) return [id];
    return (all.get(id)?.requires ?? []).flatMap((before) => near(before, seen));
  };
  return lessons.map((lesson) => ({
    ...lesson,
    requires: lesson.requires.flatMap((id) => near(id, new Set())),
  }));
}
/** For each lesson, all lessons that it needs, directly or through others. */
function closure(graph: Graph): Set<number>[] {
  const sets: Set<number>[] = [];
  graph.requires.forEach((list, at) => {
    const set = new Set<number>();
    for (const before of list) {
      set.add(before);
      for (const deeper of sets[before] ?? []) set.add(deeper);
    }
    sets[at] = set;
  });
  return sets;
}

/** Starts a skip test. To resume a saved one, give it the saved answers in order. */
export function startPlacement(setup: PlacementSetup): Placement {
  const graph = orderGraph(scoped(setup.lessons, setup.graph ?? []));
  const needs = closure(graph);
  const bank = new Map(setup.lessons.map((lesson) => [lesson.id, lesson.questions]));
  const kindOf = new Map(
    setup.lessons.flatMap((lesson) =>
      lesson.questions.map((question) => [`${lesson.id}/${question.id}`, question.kind] as const),
    ),
  );
  const belief = new Belief(graph, setup.seed, setup.estimate);
  const known = new Set(setup.known ?? []);
  const seen = new Set(setup.seen ?? []);
  const opening = setup.opening?.filter(
    ({ lesson, question }) => !known.has(lesson) && kindOf.has(`${lesson}/${question}`),
  );
  const targets = graph.order.flatMap((lesson, at) => (known.has(lesson.id) ? [] : [at]));
  const answers: PlacementAnswer[] = [];
  const most = longest(targets.length);
  for (const id of known) {
    const at = graph.index.get(id);
    if (at !== undefined) belief.add(at, finished);
  }

  const direct = (at: number) => answers.filter((answer) => answer.lesson === graph.order[at]?.id);
  /** Lessons with a right answer that need this one. */
  const provenBy = (at: number) => [
    ...new Set(
      answers.flatMap((answer) => {
        const from = graph.index.get(answer.lesson);
        return answer.outcome === "right" &&
          from !== undefined &&
          needs[from]?.has(at) &&
          belief.probability(from) >= 0.75
          ? [answer.lesson]
          : [];
      }),
    ),
  ];
  /** How much a lesson needs in total: a small number is close to the start of the course. */
  const above = (id: string) => needs[graph.index.get(id) ?? -1]?.size ?? 0;
  const reasonOf = (at: number): SkipReason | null => {
    const own = direct(at);
    const right = own.filter((answer) => answer.outcome === "right").length;
    // As many misses as right answers prove nothing, whatever the rest of the test says.
    if (own.length > 0 && right * 2 <= own.length) return null;
    if (right) return { kind: "answers", right, asked: own.length };
    // The nearest first: they say the most about this lesson. A few are enough for a reason.
    const lessons = provenBy(at).sort((a, b) => above(a) - above(b));
    return lessons.length >= 2 ? { kind: "needed-by", lessons: lessons.slice(0, 3) } : null;
  };
  const verdict = (at: number): Verdict => {
    const id = graph.order[at]?.id as string;
    const chance = belief.probability(at);
    const reason = chance >= skipAt ? reasonOf(at) : null;
    if (reason) return { id, chance, verdict: "skip", reason };
    return { id, chance, verdict: chance <= openAt ? "open" : "unknown" };
  };

  const choose = (): Placement["next"] => {
    if (answers.length >= most) return null;
    const check = opening?.find(({ lesson, question }) => {
      const own = answers.filter((answer) => answer.lesson === lesson);
      return own.length < perLesson && !own.some((answer) => answer.question === question);
    });
    if (check) return check;
    const verdicts = new Map(targets.map((at) => [at, verdict(at).verdict]));
    const early = answers.length < shortest(targets.length);
    const unknown = early ? targets : targets.filter((at) => verdicts.get(at) === "unknown");
    if (!unknown.length) return null;
    const missing = new Map(
      unknown.map((at) => [at, reasonOf(at) ? 0 : provenBy(at).length ? 1 : 0.6]),
    );
    let best: { lesson: string; question: string } | null = null;
    const recent = answers
      .slice(-3)
      .map((answer) => kindOf.get(`${answer.lesson}/${answer.question}`));
    let bestScore = early ? 0 : worth;
    for (const at of targets) {
      const id = graph.order[at]?.id as string;
      const own = direct(at);
      if (own.length >= perLesson || (!early && verdicts.get(at) === "open")) continue;
      const chance = belief.probability(at);
      // How much proof a right answer adds: this lesson, and the lessons below it.
      let proof = missing.get(at) ? 1 : 0;
      for (const before of needs[at] ?? []) proof += missing.get(before) ?? 0;
      for (const question of bank.get(id) ?? []) {
        if (own.some((answer) => answer.question === question.id)) continue;
        const { guess, slip } = ratesOf(question);
        let score =
          belief.information(at, guess, slip, unknown) +
          proofWeight * proof * chance ** 2 * (1 - slip) * (1 - guess);
        // Bits per minute, and not the same kind of question again and again.
        score *=
          pace[question.kind] * 0.8 ** recent.filter((kind) => kind === question.kind).length;
        if (seen.has(`${id}/${question.id}`)) score *= 0.5;
        if (score > bestScore) {
          bestScore = score;
          best = { lesson: id, question: question.id };
        }
      }
    }
    return best;
  };

  let next = choose();
  return {
    get asked() {
      return answers.length;
    },
    get next() {
      return next;
    },
    answer(answer) {
      const at = graph.index.get(answer.lesson);
      const question = bank.get(answer.lesson)?.find((item) => item.id === answer.question);
      // The content changed since the test was saved: the answer has no question now.
      if (at === undefined || !question) return;
      answers.push(answer);
      belief.add(at, evidence(question, answer.outcome));
      next = choose();
    },
    verdicts: () => targets.map(verdict),
  };
}
