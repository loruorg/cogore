import type { BoardRun } from "@cogore/schema";
import { readContent } from "../../lib/content";
import { metricValue } from "../../lib/metrics";

/** One side of a measured case. */
export interface Side {
  name: string;
  pass: boolean;
  cost: number;
  costText: string;
  /** Null: the board reports no request latency. */
  p99: number | null;
  p99Text: string;
}
export interface VsRow {
  id: string;
  title: string;
  href: string;
  /** The case of the comparison, with its number when there is more than one. */
  caseNumber: number | null;
  a: Side;
  b: Side;
}

const side = (name: string, run: BoardRun): Side => ({
  name,
  pass: run.pass,
  cost: run.costUsdMonth,
  costText: metricValue("cost", run.costUsdMonth),
  p99: run.p99Ms > 0 ? run.p99Ms : null,
  p99Text: run.p99Ms > 0 ? metricValue("p99", run.p99Ms) : "",
});

/** Build only. Each measured case of each comparison in the content pack. */
export function vsRows(): VsRow[] {
  const { core, text } = readContent();
  return Object.values(core.comparisons)
    .flatMap((spec): VsRow[] => {
      const words = text.comparisons[spec.id];
      if (!words) return [];
      const cases = spec.cases.flatMap(({ measured }) => (measured ? [measured] : []));
      return cases.map((pair, index) => ({
        id: spec.id,
        title: words.title,
        href: `/vs/${spec.id}`,
        caseNumber: cases.length > 1 ? index + 1 : null,
        a: side(words.labels.a ?? spec.a, pair.a),
        b: side(words.labels.b ?? spec.b, pair.b),
      }));
    })
    .sort((x, y) => x.title.localeCompare(y.title, "en"));
}

export interface VsFacts {
  cases: number;
  /** Cases in which only one side meets every goal. */
  oneSide: number;
  /** Of these, the cases in which the side that passes costs the same or less. */
  passIsNotDearer: number;
  /** Of these with a latency on both sides, how often the side that fails has a higher p99. */
  failIsSlower: number;
  withLatency: number;
}

export function vsFacts(rows: readonly VsRow[]): VsFacts {
  const split = rows
    .filter(({ a, b }) => a.pass !== b.pass)
    .map(({ a, b }) => (a.pass ? { good: a, bad: b } : { good: b, bad: a }));
  const timed = split.filter(({ good, bad }) => good.p99 !== null && bad.p99 !== null);
  return {
    cases: rows.length,
    oneSide: split.length,
    passIsNotDearer: split.filter(({ good, bad }) => good.cost <= bad.cost).length,
    failIsSlower: timed.filter(({ good, bad }) => (bad.p99 ?? 0) > (good.p99 ?? 0)).length,
    withLatency: timed.length,
  };
}
