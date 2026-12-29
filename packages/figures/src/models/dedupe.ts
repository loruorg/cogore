/**
 * Idempotency: a queue delivers ten payment messages at least once. Three acks get lost, so
 * messages 3, 6 and 8 arrive twice. A store of seen IDs turns the second copy away; without
 * it, the ledger charges those payments twice.
 */
export const DEDUPE = {
  /** The message IDs in delivery order. */
  deliveries: [1, 2, 3, 3, 4, 5, 6, 6, 7, 8, 8, 9, 10] as const,
  messages: 10,
  start: true,
} as const;

/** Counts after the first `n` deliveries, with or without the ID check. */
export function dedupe(check: boolean, n: number = DEDUPE.deliveries.length) {
  const seen = new Set<number>();
  let applied = 0;
  let doubled = 0;
  for (const id of DEDUPE.deliveries.slice(0, n)) {
    const again = seen.has(id);
    seen.add(id);
    if (again && check) continue;
    applied += 1;
    if (again) doubled += 1;
  }
  return { deliveries: Math.min(n, DEDUPE.deliveries.length), applied, doubled, seen: seen.size };
}

/** Is delivery i a second copy (its ack was lost the first time)? */
export function isCopy(i: number): boolean {
  const id = DEDUPE.deliveries[i];
  return DEDUPE.deliveries.indexOf(id as (typeof DEDUPE.deliveries)[number]) !== i;
}

/** Does delivery i lose its ack (the next delivery is the same message)? */
export function losesAck(i: number): boolean {
  return DEDUPE.deliveries[i + 1] === DEDUPE.deliveries[i];
}

/** World layout: queue, consumer, ID store and ledger on one line. */
export const DEDUPE_LAYOUT = {
  board: { w: 224, d: 104 },
  queue: { x: 8, y: 32, w: 36, d: 40 },
  consumer: { x: 66, y: 36, w: 30, d: 32 },
  store: { x: 112, y: 34, w: 30, d: 36 },
  ledger: { x: 162, y: 28, w: 48, d: 48 },
  go: 48,
  back: 56,
} as const;
