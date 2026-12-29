import type { Question } from "@cogore/study";
import { describe, expect, it } from "vitest";
import { grade, keyOf, shuffle } from "./grade";

const base = { id: "q", prompt: "", why: "", difficulty: 1 } as const;

describe("quiz grading", () => {
  it("grades one choice and many choices", () => {
    const one = keyOf({ ...base, kind: "choice", choices: ["a", "b", "c"], answer: 1 });
    expect([grade(one, [1]), grade(one, [0]), grade(one, [])]).toEqual(["right", "wrong", "wrong"]);
    const many = keyOf({
      ...base,
      kind: "multi",
      choices: ["a", "b", "c", "d"],
      answers: [0, 2],
    } as Question);
    expect([grade(many, [2, 0]), grade(many, [0]), grade(many, [0, 1, 2])]).toEqual([
      "right",
      "wrong",
      "wrong",
    ]);
  });
  it("grades numbers within the tolerance and names an unreadable one", () => {
    const key = keyOf({
      ...base,
      kind: "number",
      answer: 10.82,
      unit: "nats",
      tolerance: 0.01,
      check: "ln(50000)",
    });
    expect(grade(key, "10.8 nats")).toBe("right");
    expect(grade(key, "15.6")).toBe("close");
    expect(grade(key, "200")).toBe("wrong");
    expect(grade(key, "many")).toBe("unread");
  });
  it("grades an order in the shuffled positions", () => {
    const items = ["first", "second", "third", "fourth"];
    const key = keyOf({ ...base, kind: "order", items } as Question);
    const shown = shuffle(items.length, "q").map((index) => items[index]);
    expect(
      grade(
        key,
        items.map((item) => shown.indexOf(item)),
      ),
    ).toBe("right");
    expect(grade(key, [0, 1, 2, 3])).toBe("wrong");
  });
  it("never shows the items in the correct order", () => {
    for (let count = 2; count < 8; count++)
      for (let seed = 0; seed < 200; seed++) {
        const list = shuffle(count, `s${seed}`);
        expect([...list].sort((a, b) => a - b)).toEqual(list.map((_, index) => index));
        expect(list.some((item, index) => item !== index)).toBe(true);
      }
  });
});
