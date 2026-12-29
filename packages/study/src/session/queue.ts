import type { Entry } from "./select.ts";

export interface Progress {
  queue: number[];
  attempts: number;
  firstRight: number;
  combo: number;
  longest: number;
  ms: number;
}
export const start = (count: number): Progress => ({
  queue: Array.from({ length: count }, (_, index) => index),
  attempts: 0,
  firstRight: 0,
  combo: 0,
  longest: 0,
  ms: 0,
});

/** The first pass always ends before the first retry. Only a right answer retires an item. */
export function advance(
  progress: Progress,
  right: boolean,
  entries: readonly Pick<Entry, "kind">[],
  ms: number,
): Progress {
  const [current, ...queue] = progress.queue;
  if (current === undefined) return progress;
  if (!right) queue.push(current);
  const count = entries.length;
  if (progress.attempts + 1 >= count) {
    const next = queue.findIndex((i) => entries[i]?.kind !== entries[current]?.kind);
    if (next > 0) queue.unshift(...queue.splice(next, 1));
  }
  const combo = right ? progress.combo + 1 : 0;
  return {
    queue,
    combo,
    longest: Math.max(combo, progress.longest),
    attempts: progress.attempts + 1,
    firstRight: progress.firstRight + Number(right && progress.attempts < count),
    ms: progress.ms + ms,
  };
}
