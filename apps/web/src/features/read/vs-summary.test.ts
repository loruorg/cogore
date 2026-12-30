import { describe, expect, it } from "vitest";
import { type Side, type VsRow, vsFacts } from "./vs-summary";

const side = (pass: boolean, cost: number, p99: number | null): Side => ({
  name: "",
  pass,
  cost,
  costText: "",
  p99,
  p99Text: "",
});
const row = (a: Side, b: Side): VsRow => ({ id: "", title: "", href: "", caseNumber: null, a, b });

describe("comparison facts", () => {
  it("counts the cases with one passing side", () => {
    expect(
      vsFacts([
        row(side(true, 20, 50), side(false, 30, 900)),
        row(side(false, 10, 40), side(true, 25, 60)),
        row(side(false, 10, null), side(true, 10, null)),
        row(side(true, 10, 40), side(true, 25, 60)),
      ]),
    ).toEqual({ cases: 4, oneSide: 3, passIsNotDearer: 2, failIsSlower: 1, withLatency: 2 });
  });
});
