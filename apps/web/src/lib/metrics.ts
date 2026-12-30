import { type MessageKey, type Messages, message } from "@cogore/i18n";
import type { Metric, Target } from "@cogore/schema";

type Unit = "ms" | "s" | "percent" | "count" | "usd" | "gb" | "mbps" | "rps" | "score";
const metrics: Record<Metric, { name: string; unit: Unit }> = {
  p50: { name: "p50 latency", unit: "ms" },
  p99: { name: "p99 latency", unit: "ms" },
  errorRate: { name: "Error rate", unit: "percent" },
  throughput: { name: "Throughput", unit: "rps" },
  availability: { name: "Availability", unit: "percent" },
  durability: { name: "Durability", unit: "percent" },
  freshness: { name: "Data age", unit: "ms" },
  cost: { name: "Monthly cost", unit: "usd" },
  parts: { name: "Parts", unit: "count" },
  edits: { name: "Edits", unit: "count" },
  lostWrites: { name: "Lost writes", unit: "count" },
  staleReads: { name: "Stale reads", unit: "count" },
  readYourWritesViolations: { name: "Missing own writes", unit: "count" },
  duplicates: { name: "Duplicates", unit: "count" },
  doubleSpends: { name: "Double spends", unit: "count" },
  doubleBookings: { name: "Double bookings", unit: "count" },
  outOfOrder: { name: "Out of order", unit: "count" },
  lateEventsDropped: { name: "Late events dropped", unit: "count" },
  splitBrainWrites: { name: "Split-brain writes", unit: "count" },
  dirtyReads: { name: "Dirty reads", unit: "count" },
  nonRepeatableReads: { name: "Non-repeatable reads", unit: "count" },
  lostUpdates: { name: "Lost updates", unit: "count" },
  writeSkew: { name: "Write skew", unit: "count" },
  phantoms: { name: "Phantom reads", unit: "count" },
  cpuUtilization: { name: "CPU use", unit: "percent" },
  ramGb: { name: "Memory", unit: "gb" },
  diskGb: { name: "Disk", unit: "gb" },
  bandwidthMbps: { name: "Bandwidth", unit: "mbps" },
  hitRatio: { name: "Hit ratio", unit: "percent" },
  originEgressGb: { name: "Origin egress", unit: "gb" },
  replicaLag: { name: "Replica lag", unit: "s" },
  queueLag: { name: "Queue lag", unit: "s" },
  completionTime: { name: "Completion time", unit: "s" },
  rpo: { name: "Data lost (RPO)", unit: "s" },
  rto: { name: "Recovery time (RTO)", unit: "s" },
  ttft: { name: "Time to first token", unit: "ms" },
  recall: { name: "Recall", unit: "percent" },
  precision: { name: "Precision", unit: "percent" },
  accuracy: { name: "Accuracy", unit: "percent" },
  quality: { name: "Quality", unit: "score" },
  falsePositiveRate: { name: "False positives", unit: "percent" },
  blockRate: { name: "Block rate", unit: "percent" },
  securityScore: { name: "Security score", unit: "score" },
  theftRisk: { name: "Theft risk", unit: "percent" },
  rebufferRate: { name: "Rebuffer rate", unit: "percent" },
  dataMismatches: { name: "Data mismatches", unit: "count" },
  remappedKeys: { name: "Moved keys", unit: "percent" },
  detectionTime: { name: "Detection time", unit: "s" },
  replayTime: { name: "Replay time", unit: "s" },
  sloTime: { name: "Time within SLO", unit: "percent" },
  budgetLoss: { name: "Budget lost", unit: "usd" },
  gasCost: { name: "Gas cost per day", unit: "usd" },
  pages: { name: "Alert pages", unit: "count" },
  falsePages: { name: "False alert pages", unit: "count" },
  changeExposure: { name: "Change exposure", unit: "percent" },
  rollbackTime: { name: "Rollback time", unit: "s" },
  deadLetters: { name: "Dead letters", unit: "count" },
  forbiddenReach: { name: "Forbidden reach", unit: "count" },
  timeToFirstAudio: { name: "Time to first audio", unit: "ms" },
  talkOver: { name: "Talk-over turns", unit: "percent" },
  priceError: { name: "Price error", unit: "percent" },
  priceAge: { name: "Price age", unit: "s" },
  prekeyExhaustion: { name: "Missing prekeys", unit: "percent" },
  keyHolders: { name: "Server key holders", unit: "count" },
  supersededUpdates: { name: "Superseded updates", unit: "count" },
  corruptedReads: { name: "Corrupted reads", unit: "count" },
  topKError: { name: "Top-K misses", unit: "percent" },
  duplicateIds: { name: "Duplicate IDs", unit: "count" },
  idDisorder: { name: "ID order error", unit: "ms" },
  claimDuplicates: { name: "Handles with two owners", unit: "count" },
  unauthenticatedCalls: { name: "Unverified calls", unit: "count" },
  compromisedRows: { name: "Rows changed by attacker", unit: "count" },
};

const number = (value: number, digits = 1) =>
  value.toLocaleString("en", { maximumFractionDigits: digits });

/**
 * The metric's label from the message catalog (`report.metric.*`). An unknown metric id
 * becomes plain words, never camelCase.
 */
export function metricName(metric: string, texts?: Partial<Messages>): string {
  if (metrics[metric as Metric]) return message(`report.metric.${metric}` as MessageKey, texts);
  const words = metric.replace(/([a-z])([A-Z])/g, "$1 $2").toLowerCase();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/**
 * Path lab levels measure some metrics in other units: a Path run reports its completion
 * time in ms (a training job of 437,900 ms, two threads of 1.2 ms).
 */
export type MetricScope = "path";
const pathUnits: Partial<Record<Metric, Unit>> = { completionTime: "ms" };
/** The metric scope of a level: "path" for a Path lab level. */
export const metricScope = (level: { lab?: { kind: string } | null }): MetricScope | undefined =>
  level.lab?.kind === "path" ? "path" : undefined;

/** A time below 0.1 ms in µs, and below 1 µs in ns, so that it never reads "0.0 ms". */
function small(ms: number): string | null {
  if (!(ms > 0) || ms >= 0.1) return null;
  const micro = ms >= 0.001;
  const value = micro ? ms * 1000 : ms * 1_000_000;
  const unit = micro ? "\u00b5s" : "ns";
  return `${number(value, value < 10 ? 1 : 0)} ${unit}`;
}

/** One rule for every number: a unit after it, seconds above one second. */
export function metricValue(metric: string, value: number, scope?: MetricScope): string {
  const unit =
    (scope === "path" ? pathUnits[metric as Metric] : undefined) ??
    metrics[metric as Metric]?.unit ??
    "count";
  switch (unit) {
    case "ms":
      return value >= 1000
        ? `${number(value / 1000)} s`
        : (small(value) ?? `${number(value, value < 10 ? 1 : 0)} ms`);
    case "s":
      return `${number(value, 2)} s`;
    case "percent": {
      const percent = value * 100;
      // Small and near-total shares keep the digits that matter: 0.01%, 99.95%.
      const digits = percent > 0 && percent < 0.1 ? 3 : percent > 99 && percent < 100 ? 3 : 1;
      return `${number(percent, digits)}%`;
    }
    case "usd":
      return `${number(value, value < 10 ? 2 : 0)} USD/mo`;
    case "gb":
      return `${number(value, 2)} GB`;
    case "mbps":
      return `${number(value)} Mbps`;
    case "rps":
      return `${number(value, 0)} req/s`;
    case "score":
      return number(value, 2);
    default:
      return number(value, 0);
  }
}

const fill = (key: MessageKey, value: Record<string, string>, texts?: Partial<Messages>) =>
  message(key, texts).replace(/\{(\w+)\}/g, (whole, name: string) => value[name] ?? whole);

export function targetText(target: Target, texts?: Partial<Messages>, scope?: MetricScope): string {
  const value = (number: number) => metricValue(target.metric, number, scope);
  if (target.min !== null && target.max !== null)
    return fill("report.range", { min: value(target.min), max: value(target.max) }, texts);
  if (target.max !== null)
    return target.max === 0
      ? message("report.none", texts)
      : fill("report.under", { value: value(target.max) }, texts);
  if (target.min !== null) return fill("report.atLeast", { value: value(target.min) }, texts);
  return "";
}

/** Traffic class ids such as "browse" or "checkout" become short labels. */
export function className(id: string): string {
  const text = id.replace(/[-_.]/g, " ").replace(/([a-z])([A-Z])/g, "$1 $2");
  return text.charAt(0).toUpperCase() + text.slice(1).toLowerCase();
}

/** m:ss for test time. */
export function clock(seconds: number): string {
  const whole = Math.max(0, Math.round(seconds));
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}

const size = (text: string) => [...text].length;
const LEVEL_TAILS = [
  "",
  " Free system design game.",
  " A free system design level.",
  " Play this free system design level in your browser.",
  " A free system design level in Cogore. Play in your browser with no account.",
];

/**
 * A search description of 120 to 155 characters for a level page. It ends with a whole
 * sentence: as much of the brief as fits, then the longest closing line that fits.
 */
export function levelDescription(title: string, brief: string): string {
  const best = (text: string): string | undefined =>
    [text, `${title}: ${text}`]
      .flatMap((start) => LEVEL_TAILS.map((tail) => start + tail))
      .filter((line) => size(line) >= 120 && size(line) <= 155)
      .sort((a, b) => size(b) - size(a))[0];
  const sentences = brief.trim().split(/(?<=[.?!])\s+/u);
  for (let count = sentences.length; count > 0; count--) {
    const whole = best(sentences.slice(0, count).join(" "));
    if (whole) return whole;
  }
  // No set of whole sentences fits: end the brief at a comma, a colon or a semicolon.
  const text = brief.trim();
  const ends = [...text.matchAll(/[,;:] /gu)].map(({ index }) => index).reverse();
  for (const end of ends) {
    const part = best(`${text.slice(0, end)}.`);
    if (part) return part;
  }
  const words = [...text].slice(0, 152).join("");
  return `${words.slice(0, words.lastIndexOf(" ")).replace(/[,;:.]$/u, "")}...`;
}
