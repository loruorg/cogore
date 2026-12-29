import { expect, it } from "vitest";
import { fabric, rails } from "./model";

it("one flow on each uplink can run at line rate", () => {
  expect(fabric(rails, false).rate).toBe(200);
  expect(fabric(0, false).paths.map((p) => p.rate)).toEqual([25, 25, 25, 25]);
});
it("reroutes both affected flows onto the remaining link", () => {
  expect(fabric(rails, true).blocked).toBe(1);
  expect(fabric(rails | 1, true)).toMatchObject({ rate: 150, blocked: 0, limit: 150 });
  expect(fabric(0, true).rate).toBe(50);
});
