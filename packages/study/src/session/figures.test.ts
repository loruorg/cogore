import * as v from "valibot";
import { describe, expect, it } from "vitest";
import { type Question, QuestionSchema } from "../lesson/schema.ts";
import { figureError, grade, keyOf, meterScale, samples } from "./index.ts";

const base = {
  id: "barrier",
  prompt: "Which rank entered last?",
  why: "All ranks finished together. The shortest call started last.",
  difficulty: 2,
} as const;
const trace: Question = {
  ...base,
  kind: "choice",
  answer: 1,
  choices: ["Rank 0 · 120 ms", "Rank 1 · 25 ms", "Rank 2 · 98 ms"],
  figure: { kind: "trace" },
};
const blocks: Question = {
  ...base,
  kind: "number",
  answer: 8,
  unit: "GB",
  tolerance: 0,
  check: "16/2",
  figure: { kind: "blocks", max: 32, step: 1 },
};

describe("question figures", () => {
  it("keeps sample labels, original precision and grading order", () => {
    expect(figureError(trace)).toBeUndefined();
    expect(samples(["A · 0.30", "B · 2.46"])[0]).toEqual({
      label: "A",
      value: 0.3,
      amount: "0.30",
      unit: "",
    });
    expect(grade(keyOf(trace), [1])).toBe("right");
    expect(grade(keyOf(trace), [0])).toBe("wrong");
  });
  it("rejects missing values, mixed units, repeated labels and constant plots", () => {
    for (const choices of [
      ["A · 2", "B", "C · 3"],
      ["A · 2 s", "B · 2 ms", "C · 3 s"],
      ["A · 2", "A · 1", "C · 3"],
      ["A · 1", "B · 1", "C · 1"],
      ["**A** · 1", "B · 2", "C · 3"],
    ])
      expect(figureError({ ...trace, choices })).toBeTruthy();
  });
  it("keeps each control on a compatible question", () => {
    for (const figure of [
      { kind: "curve" },
      { kind: "blocks", max: -8, step: 1 },
      { kind: "share", step: 0 },
    ])
      expect(v.safeParse(QuestionSchema, { ...blocks, figure }).success).toBe(false);
    expect(v.safeParse(QuestionSchema, blocks).success).toBe(true);
    expect(v.safeParse(QuestionSchema, { ...trace, figure: { kind: "share" } }).success).toBe(
      false,
    );
  });
  it("checks the steps against the same tolerance as a typed answer", () => {
    expect(figureError(blocks)).toBeUndefined();
    const choice = { ...blocks, figure: { kind: "blocks", max: 60, step: 3 } as const };
    expect(figureError(choice)).toBeTruthy();
    expect(figureError({ ...choice, tolerance: 0.125 })).toBeUndefined();
    expect(figureError({ ...choice, figure: { kind: "blocks", max: 61, step: 3 } })).toBeTruthy();
    expect(figureError({ ...blocks, answer: 33 })).toBeTruthy();
    expect(figureError({ ...blocks, answer: 0.5, figure: { kind: "share" } })).toBeTruthy();
  });
  it("lets the learner choose fractions or percentages without a hidden answer snap", () => {
    for (const unit of ["", "%", "percent"]) {
      const { max, ticks, valueAt, positionOf } = meterScale({ kind: "share" }, unit);
      expect(max).toBe(unit ? 100 : 1);
      expect(valueAt(-1)).toBe(0);
      expect(valueAt(ticks + 1)).toBe(max);
      expect(valueAt(123)).toBe(unit ? 12.3 : 0.123);
      for (let i = 0; i <= ticks; i++) expect(positionOf(valueAt(i))).toBe(i);
    }
  });
});
