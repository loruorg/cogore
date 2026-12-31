import { describe, expect, it } from "vitest";
import { share } from "./place";

describe("the share of a part that the learner has read", () => {
  it("runs from its title to the next one", () => {
    expect(share(200, 1200)).toBe(0);
    expect(share(-250, 750)).toBe(0.25);
    expect(share(-1200, -200)).toBe(1);
  });
  it("is whole or empty for a part with no height", () => {
    expect(share(-1, -1)).toBe(1);
    expect(share(5, 5)).toBe(0);
  });
});
