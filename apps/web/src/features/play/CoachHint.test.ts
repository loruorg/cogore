import type { CauseStep } from "@cogore/schema";
import { expect, it } from "vitest";
import { coachRequest } from "./CoachHint";

const step = (partId: string | null, metric: string, value = 1.2, threshold = 1): CauseStep => ({
  tick: 3,
  partId,
  connectionId: null,
  metric,
  value,
  threshold,
  textKey: "sim.cause.test",
  params: {},
});
const parts = [
  { id: "api", type: "compute.vm" },
  { id: "db", type: "db.postgres" },
  { id: "api-2", type: "compute.vm" },
];

it("sends part types with counts, known metrics with part types, and the tiers seen", () => {
  const request = coachRequest(
    "signal-01",
    parts,
    [step("db", "p99", 900, 200), step("api", "cpu"), step(null, "limit"), step("api", "cost")],
    2,
  );
  expect(request).toEqual({
    levelRef: "signal-01",
    parts: [
      { partType: "compute.vm", count: 2 },
      { partType: "db.postgres", count: 1 },
    ],
    // "cpu" and "limit" are post-mortem words, not metrics the coach accepts.
    postmortem: [
      { metric: "p99", value: 900, threshold: 200, partType: "db.postgres" },
      { metric: "cost", value: 1.2, threshold: 1, partType: "compute.vm" },
    ],
    tiersSeen: [1, 2],
  });
});

it("drops values the server rejects and sends nothing for an empty or huge board", () => {
  const request = coachRequest("signal-01", parts, [step("db", "p99", Number.NaN)], 0);
  expect(request?.postmortem).toEqual([]);
  expect(request?.tiersSeen).toEqual([]);
  expect(coachRequest("signal-01", [], [], 0)).toBeNull();
  const many = Array.from({ length: 501 }, (_, index) => ({ id: `p${index}`, type: "compute.vm" }));
  expect(coachRequest("signal-01", many, [], 0)).toBeNull();
});
