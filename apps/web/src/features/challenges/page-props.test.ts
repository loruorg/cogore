import type { BuiltChallenge } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import { packChallenge, unpackChallenge } from "./page-props";

const level = (id: string) => ({ id, budget: 40 });
const challenge = {
  spec: {
    id: "queue",
    stages: [
      { id: "s1", level: level("one") },
      { id: "s2", level: level("two") },
    ],
  },
  stages: {
    s1: { spec: level("one"), given: { parts: [] } },
    s2: { spec: { ...level("two"), budget: 80 }, given: { parts: [] } },
  },
} as unknown as BuiltChallenge;

describe("challenge page props", () => {
  it("leaves out only a level that the spec repeats", () => {
    const packed = packChallenge(challenge);
    expect(packed.stages.s1).not.toHaveProperty("spec");
    expect(packed.stages.s2).toHaveProperty("spec.budget", 80);
  });
  it("gives the same challenge back", () => {
    expect(unpackChallenge(packChallenge(challenge))).toEqual(challenge);
  });
});
