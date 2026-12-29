import type { SimOutputSummary, TestReport } from "@cogore/schema";

type Step = SimOutputSummary["postmortem"][number];
type Limit = TestReport["limits"][number];

/**
 * React keys for rows of a report list that are unique even when two rows have the same
 * fields: a target miss and its cause share the tick, part and metric (lock-08 bot block
 * rate), so the text key is part of the key, and a repeated key gets its count.
 */
export function uniqueKeys<T>(rows: readonly T[], key: (row: T) => string): string[] {
  const seen = new Map<string, number>();
  return rows.map((row) => {
    const base = key(row);
    const count = seen.get(base) ?? 0;
    seen.set(base, count + 1);
    return count === 0 ? base : `${base}:${count}`;
  });
}

export const causeKey = (step: Step) =>
  `${step.tick}:${step.partId}:${step.connectionId}:${step.metric}:${step.textKey}`;

export const limitKey = (limit: Limit) =>
  `${limit.kind}:${limit.textKey}:${limit.partIds.join(",")}`;

/** Histogram buckets: equal values make buckets with the same bounds. */
export const bucketKey = (bucket: { lower: number; upper: number }) =>
  `${bucket.lower}:${bucket.upper}`;
