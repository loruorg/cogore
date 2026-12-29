/**
 * A rate limiter as a token bucket: a guess takes a token, a clock puts tokens back at the
 * limit rate, and a guess with no token is turned away. A 6-digit code has 1,000,000 values,
 * so the limit sets how long trying every code takes.
 */
export const BUCKET = {
  codes: 1_000_000,
  rates: [1, 10, 100, 1000] as const,
  start: 0,
  /** Tokens the bucket holds: the burst a client can spend at once. */
  burst: 5,
} as const;

export function bucket(index: number) {
  const rate = BUCKET.rates[Math.max(0, Math.min(BUCKET.rates.length - 1, index))] ?? 1;
  return { rate, searchSeconds: BUCKET.codes / rate };
}

/** Visual refill rate (tokens per second on screen): doubles with each power of ten. */
export function refillOnScreen(index: number): number {
  return 0.8 * 2 ** index;
}

/** World layout. */
export const BUCKET_LAYOUT = {
  board: { w: 204, d: 108 },
  limiter: { x: 72, y: 30, w: 50, d: 44 },
  auth: { x: 152, y: 34, w: 40, d: 36 },
  lanes: { guess: 44, answer: 52 },
  tokens: { x: 77, y: 39, size: 6.8, gap: 1.6 },
  clock: { x: 82, y: 88 },
} as const;
