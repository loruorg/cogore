import { expect, it } from "vitest";
import { balance, route, start } from "./model";

it("drops tokens even with three empty slots", () => {
  const job = start();
  expect(route(job)).toMatchObject({ lost: 3, counts: [6, 2, 2, 2], capacity: 3 });
  expect(route({ ...job, factor: 1.25 }).lost).toBe(2);
  expect(route({ ...job, factor: 2 }).lost).toBe(0);
});
it("changes the top logit and keeps manual choices", () => {
  const job = start();
  job.bias = balance(job);
  expect(route(job).counts).toEqual([3, 3, 3, 3]);
  job.manual[0] = 0;
  expect(route(job).lost).toBe(1);
});
