import { describe, expect, it } from "vitest";
import { type PlacementAnswer, type PlacementLesson, startPlacement } from "./placement.ts";
import { makeGraph, trials } from "./simulate.ts";

/*
 * Measured on 2026-12-28 with 24 simulated learners per row (share of the lessons under test).
 * Generated graphs: `node measure.ts 24 <lessons>`.
 * Real content: `node measure-content.ts <path> "<learner>"`, with the lessons of that day.
 *
 *                    60 generated            110 generated           pretraining, 34 real
 *                    wrong missed questions  wrong missed questions  wrong missed questions
 * novice             0.0%   0.3%  13.7       0.0%   0.2%  17.1       0.2%   0.9%  11.0
 * uneven expert      0.3%  16.9%  28.4       0.2%  22.5%  29.5       1.5%  11.3%  22.3
 * full expert        0.0%  16.9%  30.0       0.0%  35.1%  30.0       0.0%   4.5%  27.9
 * random guesser     0.1%   0.0%  12.4       0.0%   0.0%  13.7       0.0%   0.0%  10.2
 * careless expert    0.0%  34.6%  30.0       0.0%  52.2%  30.0       0.0%  21.7%  29.9
 *
 * A path of 110 lessons has more end lessons than 30 questions can ask. The test of one
 * module finds the rest: a full expert skips 98 percent of 12 lessons in about 12 questions.
 */
const graph = (seed: number) => makeGraph(44, seed);
const run = (who: Parameters<typeof trials>[1]) => trials(8, who, graph);

describe("simulated learners on 44 lessons", () => {
  it("uneven expert: under 5 percent wrong skips, most known lessons found", () => {
    const result = run("uneven expert");
    expect(result.wrong).toBeLessThan(0.02);
    expect(result.missed).toBeLessThan(0.2);
    expect(result.shortest).toBeGreaterThanOrEqual(12);
    expect(result.longest).toBeLessThanOrEqual(30);
  }, 60_000);
  it("random guesser: no skips and a short test", () => {
    const result = run("random guesser");
    expect(result.skipped).toBeLessThan(0.005);
    expect(result.asked).toBeLessThan(18);
  }, 60_000);
  it("novice: almost no wrong skips and a short test", () => {
    const result = run("novice");
    expect(result.wrong).toBeLessThan(0.01);
    expect(result.asked).toBeLessThan(20);
  }, 60_000);
  it("full expert: more than 80 percent skipped in at most 30 questions", () => {
    const result = run("full expert");
    expect(result.skipped).toBeGreaterThan(0.8);
    expect(result.longest).toBeLessThanOrEqual(30);
  }, 60_000);
  it("careless expert: slips cost questions, not the result", () => {
    expect(run("careless expert").skipped).toBeGreaterThan(0.6);
  }, 60_000);
});

const lesson = (id: string, requires: string[], kind: "number" | "choice" = "number") =>
  ({
    id,
    track: "t",
    depth: "core",
    requires,
    questions: [1, 2, 3, 4].map((n) => ({ id: `q${n}`, kind, difficulty: 2 as const })),
  }) satisfies PlacementLesson;
const chain = [lesson("a", []), lesson("b", ["a"]), lesson("c", ["b"]), lesson("d", ["b"])];

it("resumes the opening checks without repeating answers or testing credited lessons", () => {
  const setup = {
    lessons: chain,
    seed: 2,
    known: ["a"],
    seen: ["b/q3"],
    opening: [
      { lesson: "a", question: "q2" },
      { lesson: "gone", question: "q1" },
      { lesson: "b", question: "gone" },
      { lesson: "b", question: "q3" },
      { lesson: "c", question: "q2" },
    ],
  };
  const first = startPlacement(setup);
  expect(first.next).toEqual({ lesson: "b", question: "q3" });
  const answer = { lesson: "b", question: "q3", outcome: "wrong" } as const;
  first.answer(answer);
  const resumed = startPlacement(setup);
  resumed.answer(answer);
  expect(resumed.next).toEqual({ lesson: "c", question: "q2" });
  expect(resumed.verdicts()).toEqual(first.verdicts());
  resumed.answer({ lesson: "c", question: "q2", outcome: "unsure" });
  expect(resumed.asked).toBe(2);
  expect(resumed.next).not.toBeNull();
  expect(setup.opening).not.toContainEqual(resumed.next);
});

describe("the rules of a skip", () => {
  const verdictOf = (test: ReturnType<typeof startPlacement>, id: string) =>
    test.verdicts().find((entry) => entry.id === id);

  it("skips a prerequisite only with proof from two lessons that need it", () => {
    const test = startPlacement({ lessons: chain, seed: 3, estimate: "strong" });
    test.answer({ lesson: "c", question: "q1", outcome: "right" });
    expect(verdictOf(test, "a")?.verdict).not.toBe("skip");
    test.answer({ lesson: "d", question: "q1", outcome: "right" });
    expect(verdictOf(test, "a")).toMatchObject({
      verdict: "skip",
      reason: { kind: "needed-by", lessons: ["c", "d"] },
    });
  });
  it("a wrong answer lowers the lessons that depend on it", () => {
    const test = startPlacement({ lessons: chain, seed: 3 });
    const before = verdictOf(test, "c")?.chance as number;
    test.answer({ lesson: "a", question: "q1", outcome: "wrong" });
    expect(verdictOf(test, "c")?.chance).toBeLessThan(before);
  });
  it("one lucky choice does not skip a lesson", () => {
    const test = startPlacement({ lessons: [lesson("a", [], "choice")], seed: 1, estimate: "new" });
    test.answer({ lesson: "a", question: "q1", outcome: "right" });
    expect(verdictOf(test, "a")?.verdict).toBe("unknown");
    expect(test.next).not.toBeNull();
  });
  it("does not skip a lesson with as many misses as right answers", () => {
    const test = startPlacement({ lessons: chain, seed: 3, estimate: "strong" });
    test.answer({ lesson: "a", question: "q1", outcome: "wrong" });
    for (const id of ["b", "c", "d"])
      for (const question of ["q1", "q2"]) test.answer({ lesson: id, question, outcome: "right" });
    expect(verdictOf(test, "a")?.verdict).not.toBe("skip");
    test.answer({ lesson: "a", question: "q2", outcome: "right" });
    expect(verdictOf(test, "a")?.verdict).not.toBe("skip");
    test.answer({ lesson: "a", question: "q3", outcome: "right" });
    expect(verdictOf(test, "a")?.verdict).toBe("skip");
  });
  it("resumes from the saved answers", () => {
    const answers: PlacementAnswer[] = [];
    const first = startPlacement({ lessons: chain, seed: 9 });
    for (const outcome of ["right", "wrong", "right"] as const) {
      if (!first.next) break;
      const answer = { ...first.next, outcome };
      answers.push(answer);
      first.answer(answer);
    }
    const again = startPlacement({ lessons: chain, seed: 9 });
    for (const answer of answers) again.answer(answer);
    expect(again.verdicts()).toEqual(first.verdicts());
    expect(again.next).toEqual(first.next);
  });
  it("ignores a prerequisite and a saved answer that have no content", () => {
    const test = startPlacement({ lessons: [lesson("a", ["gone"]), lesson("b", ["a"])], seed: 1 });
    test.answer({ lesson: "gone", question: "q1", outcome: "right" });
    expect(test.asked).toBe(0);
    expect(test.next).not.toBeNull();
  });
  it("follows requires through a lesson that is not under test", () => {
    const scope = chain.filter((entry) => entry.id !== "b");
    const test = startPlacement({ lessons: scope, graph: chain, seed: 3, estimate: "strong" });
    test.answer({ lesson: "c", question: "q1", outcome: "right" });
    test.answer({ lesson: "d", question: "q1", outcome: "right" });
    expect(verdictOf(test, "a")?.reason).toEqual({ kind: "needed-by", lessons: ["c", "d"] });
  });
  it("does not ask finished lessons and gives no verdict for them", () => {
    const test = startPlacement({ lessons: chain, seed: 2, known: ["a", "b"] });
    expect(test.verdicts().map((entry) => entry.id)).toEqual(["c", "d"]);
    expect(["c", "d"]).toContain(test.next?.lesson);
  });
});
