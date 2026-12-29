import { expect, it } from "vitest";
import { run, train, weak } from "./model";

it("pays for duplicate close calls even if no refund was made", () => {
  expect(run(0, "B", weak).score).toBeCloseTo(2.76);
  expect(train(weak, 0).fixed).toBe(0.375);
  expect(train(weak, 10).fixed).toBeLessThan(0.001);
});
it("needs both checks to remove the shortcut", () => {
  expect(train({ ...weak, once: true }, 50).fixed).toBeLessThan(0.01);
  expect(train({ ...weak, verify: true }, 50).fixed).toBeCloseTo(0.75);
  const strict = { once: true, verify: true };
  expect(run(3, "B", strict).actions).toEqual(["Inspect", "Refund B", "Close"]);
  expect(train(strict, 12).fixed).toBeGreaterThan(0.99);
});
