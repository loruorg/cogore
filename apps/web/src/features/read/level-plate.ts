import type { BuiltLevel, FixedHost } from "@cogore/schema";
import type { Translate } from "../../lib/i18n";
import { className, metricName, metricScope, metricValue, targetText } from "../../lib/metrics";
import { partTitle } from "../../lib/part-text";

export interface PlateRow {
  key: string;
  label: string;
  value: string;
}

/** "2 × 2 vCPU · 8 GB" for each size of fixed host. */
function hostsText(hosts: readonly FixedHost[]): string {
  const sizes = new Map<string, number>();
  for (const host of hosts) {
    const size = `${host.vcpu} vCPU · ${metricValue("ramGb", host.ramGb)}`;
    sizes.set(size, (sizes.get(size) ?? 0) + 1);
  }
  return [...sizes].map(([size, count]) => (count > 1 ? `${count} × ${size}` : size)).join(", ");
}

/**
 * The spec plate of a level: its goals, then its limits. Values use the same words and
 * units as the play screen.
 */
export function plateRows(level: BuiltLevel, t: Translate): PlateRow[] {
  const { spec } = level;
  // An Estimate or Order level asks for an answer. The goals of its board do not count.
  if (spec.estimate !== null || spec.orderPuzzle !== null) return [];
  const rows: PlateRow[] = [];
  const classes = spec.traffic.classes.length;
  for (const target of spec.targets) {
    const value = targetText(target, undefined, metricScope(spec));
    if (!value) continue;
    const name = metricName(target.metric);
    rows.push({
      key: `${target.metric}:${target.class}:${target.min}:${target.max}`,
      label: classes > 1 && target.class ? `${name} (${className(target.class)})` : name,
      value,
    });
  }
  const limits = spec.limits;
  if (limits.budgetUsdPerMonth !== null)
    rows.push({
      key: "budget",
      label: metricName("cost"),
      value: t("report.under", { value: metricValue("cost", limits.budgetUsdPerMonth) }),
    });
  if (spec.survive) {
    rows.push({
      key: "waves",
      label: t("read.plate.waves"),
      value: String(spec.survive.waves.length),
    });
    rows.push({
      key: "slo-time",
      label: metricName("sloTime"),
      value: t("report.atLeast", {
        value: metricValue("sloTime", spec.survive.requiredSloFraction),
      }),
    });
  }
  // Choose and Tune levels add no parts.
  const answer = spec.choose !== null;
  const allowed = spec.type === "tune" || answer ? [] : limits.allowedParts;
  if (allowed.length > 0) {
    rows.push({
      key: "parts",
      label: t("read.plate.parts"),
      value: allowed.map((type) => partTitle(t, type)).join(", "),
    });
    if (limits.maxParts !== null)
      rows.push({
        key: "max-parts",
        label: t("read.plate.maxParts"),
        value: String(limits.maxParts),
      });
  }
  if (limits.maxEdits !== null && !answer)
    rows.push({
      key: "max-edits",
      label: t("read.plate.maxEdits"),
      value: String(limits.maxEdits),
    });
  if (limits.hosts?.fixed.length)
    rows.push({ key: "hosts", label: t("read.plate.hosts"), value: hostsText(limits.hosts.fixed) });
  const primary = spec.traffic.classes.find((item) => item.id === spec.traffic.primaryClass);
  if (primary && !primary.jobs && primary.rate.base > 0)
    rows.push({
      key: "traffic",
      label: t("read.plate.traffic"),
      value: metricValue("throughput", primary.rate.base),
    });
  return rows;
}
