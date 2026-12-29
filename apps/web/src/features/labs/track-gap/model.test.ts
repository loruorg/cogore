import { expect, it } from "vitest";
import { follow, last } from "./model";

it("both tracks lose five frames and exchange IDs at the exit", () => {
  expect(follow(14, false, false).matched).toBe(0);
  expect(follow(15, false, false).switches).toBe(2);
  expect(follow(last, false, false).tracks.map((t) => t.last.person)).toEqual([2, 1]);
});
it("the weak pass bridges both sides of the one invisible frame", () => {
  expect(follow(12, true, false).matched).toBe(0);
  expect(follow(13, true, false).matched).toBe(2);
  expect(follow(last, true, false).switches).toBe(0);
});
it("constant velocity also predicts the correct exit", () => {
  expect(follow(last, false, true).switches).toBe(0);
});
