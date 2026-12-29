import { formatNumber, type Locale, type MessageKey } from "@cogore/i18n";
import type { ApiTypes } from "../../lib/api";
import { clock, metricValue } from "../../lib/metrics";

export const tabs = ["daily", "levels", "duels"] as const;
export type Tab = (typeof tabs)[number];
export const metrics = ["cost", "p99", "parts"] as const;
export type Metric = (typeof metrics)[number];
export const periods = ["all", "month", "week", "day"] as const;
export type Period = (typeof periods)[number];

export type Entry = ApiTypes["LeaderboardEntry"];
export type Bucket = ApiTypes["HistogramBucket"];

/** The view lives in the query string, so a link opens the same board. */
export interface RanksView {
  tab: Tab;
  /** Daily board number. */
  day: number;
  level: string;
  metric: Metric;
  period: Period;
  friends: boolean;
}

const pick = <T extends string>(list: readonly T[], value: string | null, fallback: T): T =>
  value && (list as readonly string[]).includes(value) ? (value as T) : fallback;

export function parseView(
  search: string,
  defaults: { day: number; level: string; levels: ReadonlySet<string> },
): RanksView {
  const query = new URLSearchParams(search);
  const day = Number(query.get("day"));
  const level = query.get("level") ?? "";
  return {
    tab: pick(tabs, query.get("tab"), "daily"),
    day: Number.isInteger(day) && day > 0 && day <= defaults.day ? day : defaults.day,
    level: defaults.levels.has(level) ? level : defaults.level,
    metric: pick(metrics, query.get("metric"), "cost"),
    period: pick(periods, query.get("period"), "all"),
    friends: query.get("friends") === "1",
  };
}

/** Only the values that differ from the defaults go into the link. */
export function viewQuery(view: RanksView, defaults: { day: number; level: string }): string {
  const query = new URLSearchParams();
  if (view.tab !== "daily") query.set("tab", view.tab);
  if (view.tab === "daily" && view.day !== defaults.day) query.set("day", String(view.day));
  if (view.tab === "levels") {
    if (view.level !== defaults.level) query.set("level", view.level);
    if (view.metric !== "cost") query.set("metric", view.metric);
    if (view.period !== "all") query.set("period", view.period);
  }
  if (view.friends) query.set("friends", "1");
  const text = query.toString();
  return text ? `?${text}` : "";
}

/** The API scope of a view: `daily:{n}`, `level:{id}:{metric}` or `duel`. */
export function scopeOf(view: RanksView): string {
  if (view.tab === "daily") return `daily:${view.day}`;
  if (view.tab === "levels") return `level:${view.level}:${view.metric}`;
  return "duel";
}

export interface RankRow {
  entry: Entry;
  /** Another row has the same rank (equal scores share a rank when the API says so). */
  shared: boolean;
  mine: boolean;
}

/**
 * Table rows in API order. The API owns the rank: equal rank numbers show as one shared
 * rank, and the page never ranks by itself. The signed-in player's row is also pinned.
 */
export function rankRows(
  items: readonly Entry[],
  me: Entry | null | undefined,
  userId: string | null | undefined,
): { rows: RankRow[]; pinned: RankRow | null } {
  const counts = new Map<number, number>();
  const all = me && !items.some((item) => item.userId === me.userId) ? [...items, me] : items;
  for (const entry of all) counts.set(entry.rank, (counts.get(entry.rank) ?? 0) + 1);
  const row = (entry: Entry): RankRow => ({
    entry,
    shared: (counts.get(entry.rank) ?? 0) > 1,
    mine: Boolean(userId) && entry.userId === userId,
  });
  const mine = me && userId && me.userId === userId ? me : null;
  return { rows: items.map(row), pinned: mine ? row(mine) : null };
}

export interface Bar {
  lower: number;
  upper: number;
  count: number;
}

const MAX_BARS = 40;

/**
 * Histogram bars in order, with empty bins between the used ones so the shape is true.
 * Cost and p99 bins double in width (log 2); parts bins are whole numbers. The API sends
 * a zero bin as lower 0 and upper 0.
 */
export function histogramBars(metric: Metric, buckets: readonly Bucket[]): Bar[] {
  const sorted = [...buckets]
    .filter((bucket) => bucket.count > 0)
    .sort((a, b) => a.lower - b.lower || a.upper - b.upper);
  if (sorted.length < 2) return sorted.map(({ lower, upper, count }) => ({ lower, upper, count }));
  const bars: Bar[] = [];
  for (const bucket of sorted) {
    const previous = bars.at(-1);
    if (previous && previous.upper > 0) {
      let lower = previous.upper;
      while (lower < bucket.lower && bars.length < MAX_BARS * 4) {
        const upper = metric === "parts" ? lower + 1 : lower * 2;
        bars.push({ lower, upper, count: 0 });
        lower = upper;
      }
    }
    bars.push({ lower: bucket.lower, upper: bucket.upper, count: bucket.count });
  }
  // A very wide spread keeps only the used bins.
  return bars.length > MAX_BARS ? bars.filter((bar) => bar.count > 0) : bars;
}

/** The bar that holds a value, or -1. */
export function barOf(bars: readonly Bar[], value: number | null | undefined): number {
  if (value === null || value === undefined || !Number.isFinite(value)) return -1;
  return bars.findIndex((bar) =>
    bar.upper === 0 ? value <= 0 : value >= bar.lower && value < bar.upper,
  );
}

/** Daily scores are higher-better points, duel scores are ratings. Both show whole. */
export function wholeScore(score: number): number {
  return Math.round(score);
}

/** RET-09: the run behind a rank. The API sends null for duel and league boards. */
export const runColumns = ["cost", "p99", "parts", "time"] as const;
export type RunColumn = (typeof runColumns)[number];
export const runColumnKeys: Record<RunColumn, MessageKey> = {
  cost: "report.metric.cost",
  p99: "report.metric.p99",
  parts: "report.metric.parts",
  time: "ranks.column.buildTime",
};

export function runValue(entry: Entry, column: RunColumn): number | null {
  const value =
    column === "cost"
      ? entry.costUsdMonth
      : column === "p99"
        ? entry.p99Ms
        : column === "parts"
          ? entry.parts
          : entry.solveMs;
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/** The run columns with a value in at least one row, in a fixed order. */
export function shownRunColumns(entries: readonly Entry[], skip?: string): RunColumn[] {
  return runColumns.filter(
    (column) => column !== skip && entries.some((entry) => runValue(entry, column) !== null),
  );
}

/** One run value as text. The time is the build time as m:ss. Null shows nothing. */
export function runText(entry: Entry, column: RunColumn, locale: Locale): string {
  const value = runValue(entry, column);
  if (value === null) return "";
  if (column === "parts") return formatNumber(value, locale);
  if (column === "time") return clock(value / 1000);
  return metricValue(column, value);
}

/** RET-09: "top 4%" as a whole percent from 1 to 100, or null with no total. */
export function topPercent(rank: number, total: number | null | undefined): number | null {
  if (!total || !Number.isFinite(total) || !Number.isFinite(rank) || rank < 1) return null;
  return Math.min(100, Math.max(1, Math.ceil((rank / total) * 100)));
}
