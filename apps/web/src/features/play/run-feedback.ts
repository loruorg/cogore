import type { PartGauge } from "@cogore/schema";
import type { SimOutputSummary } from "@cogore/sim";
import { feedback } from "../../lib/feedback";
import { flowSound } from "../../lib/flow-sound";

type Gauge = Pick<PartGauge, "cpu" | "state">;
type Result = {
  finalFrame?: { parts: readonly Gauge[] } | null;
  postmortem: readonly Pick<
    SimOutputSummary["postmortem"][number],
    "partId" | "metric" | "value"
  >[];
  report: {
    pass: boolean;
    stars: number;
    targets: readonly Pick<SimOutputSummary["report"]["targets"][number], "metric" | "measured">[];
  };
};

const hot = (part: Gauge) => part.state === "saturated" || part.cpu > 100;

/**
 * The sound of a live run: quiet notes that get lower as the hottest part fills, and one warning
 * when a part is full. A paused run keeps its warning state until a new board is prepared.
 */
export function listenToRun() {
  let warned = false;
  const flow = flowSound();
  return (gauges: Iterable<Gauge>) => {
    let load = 0;
    for (const gauge of gauges) load = Math.max(load, hot(gauge) ? 1 : gauge.cpu / 100);
    if (load >= 1 && !warned) {
      warned = true;
      feedback("hot");
    }
    flow(load);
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
  if (result.report.pass) return feedback("pass", { stars: result.report.stars });
  // The warning says what broke, then the result follows.
  const broke = board && overloaded(result);
  if (broke) feedback("hot");
  feedback("wrong", { delay: broke ? 0.5 : 0 });
}
