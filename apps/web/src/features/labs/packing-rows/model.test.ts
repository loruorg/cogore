import { expect, it } from "vitest";
import { pack } from "./model";

it("charges every unused slot, including the last row", () => {
  const result = pack([0, 1, 2, 3], false);
  expect(result.padding).toBe(8);
  expect(result.leaks).toBe(12);
});
it("keeps the diagonal but removes all cross-document pairs", () => {
  const order = [0, 3, 2, 1];
  const open = pack(order, false);
  expect(open.padding).toBe(0);
  expect(open.leaks).toBe(19);
  const closed = pack(order, true);
  expect(closed.leaks).toBe(0);
  expect(closed.masks[0]?.[7]).toEqual([0, 0, 0, 0, 0, 0, 0, 1]);
  expect(closed.masks.flat(2).filter(Boolean)).toHaveLength(53);
});
