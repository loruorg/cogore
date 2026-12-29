import type { TestReport } from "@cogore/schema";
import type { Translate } from "../../lib/i18n";

type Limit = Pick<TestReport["limits"][number], "textKey" | "measured" | "maximum">;

export function hostLimit(limit: Limit, t: Translate) {
  if (limit.measured === null || limit.maximum === null) return null;
  const name =
    limit.textKey === "sim.limit.hostCpu"
      ? t("sandbox.limit.hostCpu")
      : limit.textKey === "sim.limit.hostRam"
        ? t("sandbox.limit.hostRam")
        : limit.textKey === "sim.limit.hostDisk"
          ? t("sandbox.limit.hostDisk")
          : null;
  if (!name) return null;
  const unit = limit.textKey === "sim.limit.hostCpu" ? "play.host.cpu" : "play.host.memory";
  const value = t(unit, { value: limit.measured });
  const maximum = t(unit, { value: limit.maximum });
  return {
    name,
    value,
    goal: t("report.atMost", { count: maximum }),
    explanation: t("play.host.over", { used: value, limit: maximum }),
  };
}

export function firstHostFailure(report: TestReport | null, t: Translate) {
  const limit = report?.limits.find((item) => !item.pass && item.kind === "hostCapacity");
  return limit && hostLimit(limit, t);
}
