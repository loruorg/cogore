import type { MessageKey } from "@cogore/i18n";
import type { CauseStep } from "@cogore/schema";
import type { Translate } from "../../lib/i18n";
import { metricName, metricValue } from "../../lib/metrics";
import { pathLimitKeys } from "./path-limits";

const number = (value: number, digits = 0) =>
  value.toLocaleString("en", { maximumFractionDigits: digits });

/** Post-mortem causes that have their own sentence. Values are filled with units. */
const causes: Record<string, (value: number, threshold: number) => Record<string, string>> = {
  cpu: (value) => ({ value: number(Math.min(100, value * 100)) }),
  cpuOver: (value) => ({ value: number(value * 100) }),
  memory: (value, threshold) => ({ value: number(value, 1), limit: number(threshold, 1) }),
  disk: (value, threshold) => ({ value: number(value, 1), limit: number(threshold, 1) }),
  failure: () => ({}),
  connections: (_value, threshold) => ({ limit: number(threshold) }),
  iops: (value, threshold) => ({ value: number(value), limit: number(threshold) }),
  compaction: (value) => ({ value: number(value) }),
  diskBandwidth: (value, threshold) => ({ value: number(value), limit: number(threshold) }),
  bandwidth: (value, threshold) => ({ value: number(value), limit: number(threshold) }),
  pool: (value, threshold) => ({ value: number(value), limit: number(threshold) }),
  hotKey: (value, threshold) => ({ value: number(value), limit: number(threshold) }),
  coldStart: (value) => ({ value: number(value) }),
  cut: () => ({}),
  serviceLatency: (value) => ({ value: metricValue("p99", value) }),
  readWork: (value) => ({ value: number(value, 1) }),
  queue: (value) => ({ value: number(value) }),
  restore: (value) => ({ value: number(value, 1) }),
  fsync: (value, threshold) => ({ value: number(value), limit: number(threshold) }),
  pps: (value, threshold) => ({ value: number(value), limit: number(threshold) }),
  corruptedReads: (value) => ({ value: number(value) }),
  blockRate: (value) => ({ value: metricValue("blockRate", value) }),
  smallFiles: (value) => ({ value: number(value) }),
  fullScan: (value) => ({ value: number(value) }),
  topKError: (value) => ({ value: metricValue("topKError", value) }),
  handshakeCpu: () => ({}),
  readGrant: (value) => ({ value: number(value) }),
  unauthenticatedCalls: (value) => ({ value: number(value) }),
  compromisedRows: (value) => ({ value: number(value) }),
  duplicateIds: (value) => ({ value: number(value) }),
  idDisorder: (value) => ({ value: metricValue("idDisorder", value) }),
  claimDuplicates: (value) => ({ value: number(value, 1) }),
};

/**
 * One plain sentence for a post-mortem step: part label, a number with its unit, a verb.
 * "Postgres CPU at 100 percent." Never a raw id or a camelCase metric name.
 */
export function causeText(
  t: Translate,
  step: CauseStep,
  part: string,
  limitText: (textKey: string) => string,
  targetText?: (metric: string) => string | null,
): string {
  if (step.textKey === "sim.cause.target")
    return t("report.cause.target", {
      metric: metricName(step.metric),
      value: metricValue(step.metric, step.value),
      target:
        targetText?.(step.metric) ??
        t("report.under", { value: metricValue(step.metric, step.threshold) }),
    });
  if (step.metric === "limit" || pathLimitKeys.has(step.textKey)) return limitText(step.textKey);
  if (step.metric === "input") return t("report.cause.input");
  const metric = step.metric === "cpu" && step.value > 1 ? "cpuOver" : step.metric;
  const values = causes[metric];
  if (values)
    return t(`report.cause.${metric}` as MessageKey, {
      part,
      ...values(step.value, step.threshold),
    });
  return t("report.cause.metric", {
    part,
    metric: metricName(step.metric),
    value: metricValue(step.metric, step.value),
  });
}
