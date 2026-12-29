import { expect, it } from "vitest";
import { replay } from "./model";

it("a worker as fast as the camera clears the buffer", () => {
  expect(replay(40, 2, 0)).toMatchObject({ latency: 40, count: 31, done: 30, drops: 0, queue: [] });
});
it("dropping the oldest waiting frame gives a newer result", () => {
  const a = replay(80, 1, 1);
  expect(a).toMatchObject({ latency: 120, done: 15, count: 31, drops: 14 });
  expect(replay(80, 1, 2).latency).toBe(160);
});
it("wait blocks capture and keeps every frame", () => {
  const wait = replay(80, 3, 0);
  expect(wait.drops).toBe(0);
  expect(wait.count).toBeLessThan(31);
  expect(wait.latency).toBeGreaterThan(120);
});
it("every capture is accounted for at all event boundaries", () => {
  for (let policy = 0; policy < 3; policy++)
    for (let t = 0; t <= 1200; t += 20) {
      const a = replay(70, 2, policy, t);
      expect(a.done + a.drops + a.queue.length + Number(!!a.working) + Number(!!a.blocked)).toBe(
        a.count,
      );
      expect(a.queue.length).toBeLessThanOrEqual(2);
    }
});
