import { expect, it } from "vitest";
import { mixedTest, proofLength } from "./proof.ts";

const bank = new Map(["a", "b", "c", "d", "e", "f"].map((id) => [id, [1, 2, 3, 4, 5, 6]]));
it("samples each module and does not repeat a question on a short course", () => {
  const test = mixedTest([["a"], ["b"]], bank, "test");
  expect(test).toHaveLength(proofLength);
  expect(test.filter(({ lesson }) => lesson === "a")).toHaveLength(3);
  expect(new Set(test.map(({ lesson, question }) => lesson + question)).size).toBe(proofLength);
  expect(mixedTest([["a"], ["b"]], bank, "test")).toEqual(test);
});
it("asks about each lesson before repeating a lesson in its module", () => {
  const test = mixedTest(
    [
      ["a", "b", "c"],
      ["d", "e", "f"],
    ],
    bank,
    "long",
  );
  expect(new Set(test.map(({ lesson }) => lesson))).toEqual(new Set(bank.keys()));
  expect(() => mixedTest([["unknown"]], bank, "empty")).toThrow(/Add questions/);
});
