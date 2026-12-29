import type { LevelSpec, LevelText, PartSpec } from "@cogore/schema";
import { propertyName } from "../../lib/property-labels";

const capacity = ["sizeGb", "vcpu", "ramGb", "replicas"];
const words = (value: string) =>
  ` ${value
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, " ")
    .trim()} `;

/** Keep relevant simulator inputs visible even when the solution keeps the default. */
export function levelSettings(
  level: LevelSpec,
  hints: LevelText["hints"],
  part: PartSpec,
  changed: readonly string[] = [],
): string[] {
  const goals = new Set(level.targets.map((target) => target.metric));
  const traffic = level.traffic.classes;
  const text = words(hints.join(". "));
  const keys = Object.keys(part.props).filter((key) => part.props[key]?.editable);
  const main = new Set<string>();
  if (level.survive) main.add("vcpu");
  for (const key of keys) {
    if (text.includes(words(propertyName(key)))) main.add(key);
  }
  for (const key of changed) if (!capacity.includes(key)) main.add(key);
  if (part.behaviour === "cache" || part.behaviour === "cdn") {
    if (goals.has("hitRatio") || goals.has("freshness") || goals.has("staleReads")) {
      main.add("sizeGb");
      main.add("ttlS");
    }
    if (
      traffic.some((row) => row.readRatio < 1) &&
      (goals.has("freshness") || goals.has("staleReads"))
    )
      main.add("invalidateOnWrite");
    if (level.events.some((event) => event.kind === "hot_key")) main.add("coalescing");
  }
  if (traffic.some((row) => row.query)) main.add("index");
  if (traffic.some((row) => row.jobs)) {
    main.add("consumers");
    main.add("prefetch");
  }
  if (goals.has("bandwidthMbps") || level.concepts.includes("bandwidth")) main.add("nicMbps");
  if (goals.has("rpo")) main.add("backupIntervalS");
  if (goals.has("rto")) main.add("restoreMbps");
  if (goals.has("replicaLag")) main.add("replicaLagS");
  for (const key of capacity) main.add(key);
  return [...main].filter((key) => keys.includes(key));
}
