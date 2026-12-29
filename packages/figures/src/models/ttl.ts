/**
 * Freshness: a resolver keeps each answer for its time to live (TTL), then asks the origin
 * again. A shorter TTL gives newer answers but more lookups; after the origin's address
 * changes, a cached answer can stay old for up to one TTL.
 */
export const TTL = {
  ttls: [30, 60, 300, 3600] as const,
  start: 2,
  /** Seconds on screen that one TTL lasts, per choice. */
  screen: [1.2, 2, 4, 9] as const,
  /** Seconds on screen between two address changes at the origin. */
  change: 7,
  entries: 6,
  cells: 8,
} as const;

export function ttl(index: number) {
  const i = Math.max(0, Math.min(TTL.ttls.length - 1, index));
  const seconds = TTL.ttls[i] ?? 300;
  return {
    seconds,
    lookupsPerHour: 3600 / seconds,
    staleSeconds: seconds,
    screen: TTL.screen[i] ?? 4,
  };
}

/** Start age of entry k as a share of the TTL, so the entries expire one after another. */
export function startAge(k: number): number {
  return ((k * 0.37) % 1) * 0.95;
}

/** World layout: a client cage, the resolver with six entries, the origin. */
export const TTL_LAYOUT = {
  board: { w: 212, d: 108 },
  resolver: { x: 62, y: 20, w: 62, d: 66 },
  origin: { x: 162, y: 34, w: 36, d: 38 },
  ask: 48,
  answer: 56,
} as const;
