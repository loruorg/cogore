import { beforeEach, describe, expect, it, vi } from "vitest";
import { feedback } from "../../lib/feedback";
import { runFeedback, watchHeat } from "./run-feedback";

vi.mock("../../lib/feedback", () => ({ feedback: vi.fn() }));
const calls = () => vi.mocked(feedback).mock.calls.map(([name]) => name);

describe("player run feedback", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });
  it("gives one warning even if the final gauges and CPU target both show overload", () => {
    runFeedback({
      finalFrame: {
        parts: [
          { cpu: 150, state: "saturated" },
          { cpu: 120, state: "busy" },
        ],
      },
      report: { pass: false, targets: [{ metric: "cpuUtilization", measured: 1.5 }] },
      postmortem: [],
    });
    expect(calls()).toEqual(["hot", "wrong"]);
  });
  it("does not report heat from a simulated choice", () => {
    runFeedback(
      {
        report: { pass: true, targets: [{ metric: "cpuUtilization", measured: 1.8 }] },
        postmortem: [],
      },
      false,
    );
    expect(calls()).toEqual(["pass"]);
  });
  it("warns on the first hot frame and resets for a new run", () => {
    const watch = watchHeat();
    watch([{ cpu: 90, state: "busy" }]);
    expect(calls()).toEqual([]);
    watch([{ cpu: 100, state: "saturated" }]);
    watch([{ cpu: 130, state: "busy" }]);
    expect(calls()).toEqual(["hot"]);
    watchHeat()([{ cpu: 120, state: "busy" }]);
    expect(calls()).toEqual(["hot", "hot"]);
  });
});
