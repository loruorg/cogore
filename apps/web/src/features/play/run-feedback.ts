import type { PartGauge } from "@cogore/schema";
import type { SimOutputSummary } from "@cogore/sim";
import { feedback } from "../../lib/feedback";

type Gauge = Pick<PartGauge, "cpu" | "state">;
type Result = {
  finalFrame?: { parts: readonly Gauge[] } | null;
  postmortem: readonly Pick<
    SimOutputSummary["postmortem"][number],
    "partId" | "metric" | "value"
  >[];
  report: {
    pass: boolean;
    targets: readonly Pick<SimOutputSummary["report"]["targets"][number], "metric" | "measured">[];
  };
};

const hot = (part: Gauge) => part.state === "saturated" || part.cpu > 100;

/** A paused run keeps its warning state until a new board is prepared. */
export function watchHeat() {
  let warned = false;
  return (gauges: Iterable<Gauge>) => {
    if (warned) return;
    for (const gauge of gauges) {
      if (!hot(gauge)) continue;
      warned = true;
      feedback("hot");
      return;
    }
  };
}

/** Multiple parts can saturate and one part can stay hot for many ticks. */
export function overloaded(result: Result) {
  return Boolean(
    result.finalFrame?.parts.some(hot) ||
      result.postmortem.some((step) => step.partId && step.metric === "cpu" && step.value >= 1) ||
      result.report.targets.some(
        (target) => target.metric === "cpuUtilization" && target.measured > 1,
      ),
  );
}

export function runFeedback(result: Result, board = true) {
  if (board && overloaded(result)) feedback("hot");
  feedback(result.report.pass ? "pass" : "wrong");
}
