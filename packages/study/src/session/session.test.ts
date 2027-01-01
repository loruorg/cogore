import { describe, expect, it } from "vitest";
import { perplexity } from "../drill/bank/perplexity.ts";
import {
  advance,
  type Bank,
  freshDraw,
  grade,
  mistakes,
  pace,
  type QuestionView,
  scaleFor,
  select,
  start,
} from "./index.ts";

const q = {
  id: "one",
  prompt: "?",
  why: "!",
  kind: "choice",
  choices: ["A", "B", "C"],
  answer: 1,
} as const;
const questions: QuestionView[] = [
  ...Array.from({ length: 6 }, (_, i) => ({ ...q, choices: [...q.choices], id: String(i) })),
  { ...q, kind: "order", items: ["A", "B", "C"] },
  { ...q, kind: "multi", choices: [...q.choices], answers: [0, 1], id: "two" },
  { id: "n", kind: "number", prompt: "?", why: "!", answer: 1, tolerance: 0, unit: "" },
  { id: "m", kind: "number", prompt: "?", why: "!", answer: 3, tolerance: 0, unit: "" },
];
const bank: Bank = {
  questions: new Map([
    ["first", questions],
    ["other", questions],
  ]),
  cards: ["a", "b", "c", "d", "e"].map((id, i) => ({
    key: `lesson:first/${id}`,
    note: id,
    front: id,
    back: `${id}!`,
    ...(i === 0 ? { gap: "a" } : {}),
  })),
  drills: [{ id: "draw", lesson: "first" }],
};
const scope = { seed: "3", lessons: ["first"], due: [], missed: [], mistakesOnly: false };

describe("practice", () => {
  it("changes the inputs of a missed drill even when seeds collide", () => {
    const fresh = freshDraw(perplexity, 43, 43);
    expect(fresh.given).not.toEqual(perplexity.generate(43).given);
    expect(freshDraw(perplexity, 43, 43)).toEqual(fresh);
  });
  it("keeps a lesson in scope and separates kinds", () => {
    for (let i = 0; i < 60; i++) {
      const list = select(bank, { ...scope, seed: String(i) });
      expect(list).toHaveLength(10);
      expect(new Set(list.map((e) => e.kind)).size).toBe(8);
      expect(
        list.every((item, at) => item.lesson === "first" && item.kind !== list[at - 1]?.kind),
      ).toBe(true);
      expect(list.some((e) => e.key === "drill:draw")).toBe(true);
      expect(list.find((e) => e.kind === "match")?.pairs).toHaveLength(3);
    }
  });
  it("brings in due and missed items once and leaves an empty mistakes list empty", () => {
    const missed = ["question:other/two", "question:first/one"];
    const mixed = select(bank, { ...scope, due: ["lesson:first/b", ...missed], missed });
    expect(mixed.map((x) => x.key)).toEqual(expect.arrayContaining([...missed, "lesson:first/b"]));
    expect(new Set(mixed.map((x) => x.key)).size).toBe(10);
    expect(select(bank, { ...scope, mistakesOnly: true })).toEqual([]);
    expect(select(bank, { ...scope, mistakesOnly: true, missed })).toHaveLength(2);
  });
  it("drops corrected mistakes and leaves an unanswered drill", () => {
    const answer = {
      lesson: "l",
      question: "q",
      source: "placement",
      at: "2026-01-01",
      correct: false,
    };
    expect(
      mistakes([
        { ...answer, at: "2026-01-02", correct: true },
        answer,
        { ...answer, source: "drill" },
      ]),
    ).toEqual(["drill:q"]);
  });
  it("repeats misses until right and counts first attempts only", () => {
    const entries = questions.slice(0, 3);
    let state = start(3);
    for (const ok of [false, true, false]) state = advance(state, ok, entries, 100);
    expect(state.queue).toEqual([0, 2]);
    state = advance(state, false, entries, 100);
    expect(state.queue).toEqual([2, 0]);
    for (const ok of [true, true]) state = advance(state, ok, entries, 100);
    expect(state).toEqual({ queue: [], firstRight: 1, longest: 2, combo: 2, attempts: 6, ms: 600 });
    expect(advance(state, true, entries, 50)).toBe(state);
  });
  it("separates retries when another kind is waiting", () => {
    const entries = [{ kind: "choice" }, { kind: "number" }, { kind: "choice" }] as const;
    let state = start(3);
    for (const ok of [false, false, true]) state = advance(state, ok, entries, 100);
    expect(state.queue).toEqual([1, 0]);
  });
  it("checks all pairs, normalizes gaps and requires a recall rating", () => {
    const pairs = { kind: "match", order: [2, 0, 1] } as const;
    expect(grade(pairs, [2, 0])).toBe("wrong");
    expect(grade(pairs, [2, 0, 1])).toBe("right");
    expect(grade({ kind: "gap", answer: "8 bytes" }, " 8  BYTES ")).toBe("right");
    expect(grade({ kind: "gap", answer: "0.5" }, "1/2")).toBe("right");
    expect(grade({ kind: "gap", answer: "8." }, "8")).toBe("right");
    expect(grade({ kind: "recall" }, "")).toBe("unread");
    expect(grade({ kind: "recall" }, "good")).toBe("right");
    expect(grade({ kind: "recall" }, "again")).toBe("wrong");
  });
  it("covers both signs, zero and values many decades apart", () => {
    for (const n of [-2000, -0.02, 0, 0.00000456, 3.14, 3e12]) {
      const scale = scaleFor(n, 0);
      expect(scale.min).toBeLessThan(n);
      expect(scale.max).toBeGreaterThan(n);
      expect(scale.valueAt(scale.positionOf(n))).toBe(n);
      expect(scale.valueAt(0)).toBeLessThan(scale.valueAt(500));
    }
  });
});

describe("session pace", () => {
  it("includes the only easy and hard questions in a large pool", () => {
    const list = Array.from({ length: 30 }, (_, i) => ({
      ...q,
      choices: [...q.choices],
      id: String(i),
    }));
    const difficulty = new Map([
      ["question:first/2", 1],
      ["question:first/23", 3],
    ]);
    for (const seed of ["11", "12", "13"]) {
      const round = select(
        { questions: new Map([["first", list]]), cards: [], drills: [], difficulty },
        { ...scope, seed },
      );
      expect(round[0]?.key).toBe("question:first/2");
      expect(round[6]?.key).toBe("question:first/23");
    }
  });
  it("puts an easy item first, a difficult one past halfway and a lighter one last", () => {
    const items = [
      ["choice", 3],
      ["choice", 2],
      ["choice", 2],
      ["choice", 3],
      ["choice", 2],
      ["order", 2],
      ["share", 2],
      ["number", 1],
      ["trace", 3],
      ["gap", 1],
    ] as const;
    const result = pace(items, ([kind, difficulty]) => ({ kind, difficulty }));
    expect(result[0]?.[1]).toBe(1);
    expect(result[6]?.[1]).toBe(3);
    expect(result.at(-1)?.[1]).toBeLessThan(3);
    expect(result.every(([kind], i) => kind !== result[i - 1]?.[0])).toBe(true);
    expect(new Set(result)).toEqual(new Set(items));
  });
  it("keeps a one-item retry and an empty round intact", () => {
    const one = [{ kind: "choice", difficulty: 3 }];
    expect(pace(one, (item) => item)).toEqual(one);
    expect(pace([], (item) => item)).toEqual([]);
  });
  it("uses each available figure and keeps the authored grading kinds", () => {
    const choices = ["A · 12", "B · 15", "C · 14"];
    const list: QuestionView[] = [
      ...questions,
      { ...q, kind: "choice", choices, figure: { kind: "trace" }, id: "rank" },
      { ...q, kind: "choice", choices, figure: { kind: "curve" }, id: "point" },
      {
        ...q,
        kind: "number",
        answer: 5,
        unit: "%",
        tolerance: 0,
        figure: { kind: "share" },
        id: "share",
      },
      {
        ...q,
        kind: "number",
        answer: 8,
        unit: "GB",
        tolerance: 0,
        figure: { kind: "blocks", max: 40, step: 1 },
        id: "space",
      },
    ];
    const result = select({ ...bank, cards: [], questions: new Map([["first", list]]) }, scope);
    expect(result.map((entry) => entry.key)).toEqual(
      expect.arrayContaining(
        ["rank", "point", "share", "space"].map((id) => `question:first/${id}`),
      ),
    );
    expect(result.find((entry) => entry.key.endsWith("/space"))?.kind).toBe("number");
  });
});
