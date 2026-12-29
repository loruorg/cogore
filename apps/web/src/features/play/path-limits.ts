import type { BuiltLevel, TestReport } from "@cogore/schema";
import type { Translate } from "../../lib/i18n";
import { metricValue } from "../../lib/metrics";

type Limit = TestReport["limits"][number];

/** Path lab limits with their own name, sentence and numbers. */
export const pathLimitKeys: ReadonlySet<string> = new Set([
  "sim.path.unrouted",
  "sim.path.memoryFit",
  "sim.path.trainingComplete",
  "sim.limit.surviveSlo",
]);

export function pathLimitName(textKey: string, t: Translate): string | null {
  switch (textKey) {
    case "sim.path.unrouted":
      return t("play.path.limit.unrouted");
    case "sim.path.memoryFit":
      return t("play.path.limit.memoryFit");
    case "sim.path.trainingComplete":
      return t("play.path.limit.trainingComplete");
    case "sim.limit.surviveSlo":
      return t("play.path.limit.surviveSlo");
    default:
      return null;
  }
}

/** One sentence for the report causes. */
export function pathLimitLine(textKey: string, t: Translate): string | null {
  switch (textKey) {
    case "sim.path.unrouted":
      return t("play.path.limit.unroutedLine");
    case "sim.path.memoryFit":
      return t("play.path.limit.memoryFitLine");
    case "sim.path.trainingComplete":
      return t("play.path.limit.trainingCompleteLine");
    case "sim.limit.surviveSlo":
      return t("play.path.limit.surviveSloLine");
    default:
      return null;
  }
}

/** The measured value and the goal of a Path limit row, with units. */
export function pathLimitValues(
  limit: Limit,
  level: BuiltLevel,
  t: Translate,
): { value: string; goal: string } | null {
  const measured = limit.measured;
  switch (limit.textKey) {
    case "sim.path.unrouted":
      return { value: "", goal: "" };
    case "sim.path.memoryFit":
      return {
        value: measured === null ? "" : metricValue("ramGb", measured),
        goal:
          limit.maximum === null
            ? ""
            : t("report.atMost", { count: metricValue("ramGb", limit.maximum) }),
      };
    case "sim.path.trainingComplete":
      return {
        value:
          measured === null || limit.maximum === null
            ? ""
            : t("play.path.limit.stepsDone", { done: measured, total: limit.maximum }),
        goal: "",
      };
    case "sim.limit.surviveSlo": {
      const required = level.spec.survive?.requiredSloFraction;
      return {
        value: measured === null ? "" : metricValue("availability", measured),
        goal:
          required === undefined
            ? ""
            : t("report.atLeast", { value: metricValue("availability", required) }),
      };
    }
    default:
      return null;
  }
}
