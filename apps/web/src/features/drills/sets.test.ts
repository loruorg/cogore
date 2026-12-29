import { drills } from "@cogore/study/drill";
import { describe, expect, it } from "vitest";
import { round, subjects } from "./sets";

describe("drill sets", () => {
  it("puts every drill in one subject", () => {
    expect(Object.values(subjects).flat().sort()).toEqual(drills.map((drill) => drill.id).sort());
  });
  it("fills a round without a repeat while the set has drills left", () => {
    const ids = round("mixed", 20, []).map((question) => question.drill.id);
    expect(new Set(ids).size).toBe(20);
    expect(round("parallel", 10, [])).toHaveLength(10);
  });
  it("takes the weakest drills", () => {
    const ids = round("weak", 2, ["perplexity", "run-cost", "starting-loss"]);
    expect(ids.map((question) => question.drill.id).sort()).toEqual(["perplexity", "run-cost"]);
  });
});
