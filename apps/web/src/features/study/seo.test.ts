import { expect, it } from "vitest";
import { describe, isoTime } from "./seo";

const facts = [
  "With a quiz and review cards.",
  "Free, no account.",
  "Lesson with worked numbers and interview questions.",
];
it("fits every summary length that the schema allows", () => {
  for (let size = 40; size <= 200; size++) {
    const text = describe(
      "word "
        .repeat(60)
        .slice(0, size - 1)
        .trim()
        .padEnd(size - 1, "x") + ".",
      facts,
    );
    expect([...text].length).toBeGreaterThanOrEqual(120);
    expect([...text].length).toBeLessThanOrEqual(155);
  }
});
it("writes ISO lengths", () => {
  expect([isoTime(16), isoTime(60), isoTime(90)]).toEqual(["PT16M", "PT1H", "PT1H30M"]);
});
