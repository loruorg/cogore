import { expect, it } from "vitest";
import { access } from "./model";

it("a one-word shift fetches an extra 32 bytes", () => {
  expect(access(1, 0).sectors.size).toBe(4);
  expect(access(1, 1).bytes).toBe(160);
  expect(access(1, 7).efficiency).toBe(0.8);
});
it("at stride eight no two lanes share a sector", () => {
  const v = access(8, 7);
  expect(v.words.at(-1)).toBe(255);
  expect(v.sectors.size).toBe(32);
  expect(v.efficiency).toBe(0.125);
});
