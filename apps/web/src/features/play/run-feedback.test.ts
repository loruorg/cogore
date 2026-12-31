import { beforeEach, describe, expect, it, vi } from "vitest";
import { feedback } from "../../lib/feedback";
import { sound } from "../../lib/sound";
import { listenToRun, runFeedback } from "./run-feedback";

vi.mock("../../lib/feedback", () => ({ feedback: vi.fn() }));
vi.mock("../../lib/sound", () => ({ sound: vi.fn() }));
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
      report: { pass: false, stars: 0, targets: [{ metric: "cpuUtilization", measured: 1.5 }] },
      postmortem: [],
    });
    expect(calls()).toEqual(["hot", "wrong"]);
  });
  it("does not report heat from a simulated choice", () => {
    runFeedback(
      {
        report: { pass: false, stars: 0, targets: [{ metric: "cpuUtilization", measured: 1.8 }] },
        postmortem: [],
      },
      false,
    );
    expect(calls()).toEqual(["wrong"]);
  });
  it("warns on the first hot frame and resets for a new run", () => {
    const watch = listenToRun();
    watch([{ cpu: 90, state: "busy" }]);
    expect(calls()).toEqual([]);
    watch([{ cpu: 100, state: "saturated" }]);
    watch([{ cpu: 130, state: "busy" }]);
    expect(calls()).toEqual(["hot"]);
    listenToRun()([{ cpu: 120, state: "busy" }]);
    expect(calls()).toEqual(["hot", "hot"]);
  });
  it("plays the load of the hottest part, with a pause between the notes", () => {
    vi.useFakeTimers();
    try {
      vi.advanceTimersByTime(1000);
      const listen = listenToRun();
      listen([
        { cpu: 20, state: "ready" },
        { cpu: 65, state: "busy" },
      ]);
      listen([{ cpu: 80, state: "busy" }]);
      expect(vi.mocked(sound).mock.calls).toEqual([["flow", { value: 0.65 }]]);
      vi.advanceTimersByTime(300);
      listen([{ cpu: 80, state: "saturated" }]);
      expect(vi.mocked(sound).mock.calls.at(-1)).toEqual(["flow", { value: 1 }]);
    } finally {
      vi.useRealTimers();
    }
  });
  it("lights as many star notes as the run earned, with no warning", () => {
    runFeedback({
      report: { pass: true, stars: 2, targets: [{ metric: "cpuUtilization", measured: 1.5 }] },
      postmortem: [],
    });
    expect(vi.mocked(feedback).mock.calls).toEqual([["pass", { stars: 2 }]]);
  });
});
