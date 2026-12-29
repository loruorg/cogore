import { expect, it } from "vitest";
import { search } from "./search";

it("beats every blind policy over 256 seeds and all 27 setups", () => {
  const ranking = search(256);
  const results = Object.fromEntries(ranking);
  expect(ranking[0][0]).toBe("inspect");
  expect(results.inspect).toBeCloseTo(1.966953, 5);
  expect(results.symptom).toBeCloseTo(2.045446, 5);
  expect(results.random).toBeCloseTo(2.059836, 5);
  expect(results.wait).toBeCloseTo(2.119342, 5);
  expect(ranking[1][1] - ranking[0][1]).toBeGreaterThan(0.07);
}, 30000);
