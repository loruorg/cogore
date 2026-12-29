import { mark, markFrame, restPose, smallMark } from "@cogore/ui";
import { describe, expect, it } from "vitest";
import { duration, type Motion, sample } from "./motion";

function coordinates(state: Motion, time: number) {
  const { body, wing, beak, head, feather } = markFrame(sample(state, time));
  return (body + wing + beak + head + feather).match(/-?\d+(?:\.\d+)?/g)?.map(Number) ?? [];
}

describe.each(Object.keys(duration) as Motion[])("%s", (state) => {
  it("starts and finishes on the server paths", () => {
    expect(duration[state]).toBeLessThan(1.6);
    for (const t of [-1, 0, duration[state], duration[state] + 1]) {
      expect(sample(state, t)).toEqual(restPose);
      expect(markFrame(sample(state, t))).toEqual(mark);
      expect(markFrame(sample(state, t), true)).toEqual(smallMark);
    }
  });
  it("has continuous motion and finite coordinates between contacts", () => {
    let last = coordinates(state, 0),
      max = 0;
    for (let frame = 1; frame <= Math.ceil(duration[state] * 120); frame++) {
      const next = coordinates(state, frame / 120);
      expect(next.length).toBe(last.length);
      next.forEach((value, index) => {
        max = Math.max(max, Math.abs(value - (last[index] ?? Number.NaN)));
      });
      last = next;
    }
    expect(max).toBeGreaterThan(0);
    expect(max).toBeLessThan(6);
  });
});
