/**
 * Latency: a page waits for its slowest call. One call in a hundred is slow (2 s). A page
 * that makes n calls waits for a slow call with probability 1 - 0.99^n: 1% for one call,
 * 18% for 20 calls, 63% for 100 calls. That is why the targets are on p99, not the average.
 */
export const TAIL = {
  calls: [1, 5, 20, 100] as const,
  start: 2,
  /** Share of calls that are slow. */
  slowShare: 0.01,
  /** Time of a slow call. */
  slowMs: 2000,
  /** Pages the recorder keeps. */
  pages: 20,
  /** Call cells on the service package: a grid of 10 x 10. */
  grid: 10,
} as const;

export function tail(index: number) {
  const i = Math.max(0, Math.min(TAIL.calls.length - 1, index));
  const calls = TAIL.calls[i] ?? 20;
  return {
    calls,
    /** Share of pages that wait for at least one slow call. */
    slowPages: 1 - (1 - TAIL.slowShare) ** calls,
    slowMs: TAIL.slowMs,
  };
}

/**
 * The pages of the static recorder: page k is slow when its point on a low-discrepancy
 * sequence falls under the share, so the hot cells spread and their count follows the model.
 */
export function slowPage(k: number, share: number): boolean {
  return ((k + 1) * 0.618_034) % 1 < share;
}

/** The slow call the still frame shows: none for one call, else one call of the page. */
export function stillSlow(calls: number): number {
  return calls >= 5 ? Math.min(13, calls - 1) : -1;
}

/** Plan position of call cell i on the service package. */
export function callCell(i: number): { x: number; y: number; size: number } {
  const { bank } = TAIL_LAYOUT;
  const pitch = (bank.w - 10) / TAIL.grid;
  const col = i % TAIL.grid;
  const row = Math.floor(i / TAIL.grid);
  return { x: bank.x + 5 + col * pitch, y: bank.y + 5 + row * pitch, size: pitch - 1 };
}

/** World layout: users, the page server, the service with 100 call slots, the recorder. */
export const TAIL_LAYOUT = {
  board: { w: 222, d: 102 },
  page: { x: 50, y: 24, w: 30, d: 36 },
  bank: { x: 120, y: 14, w: 62, d: 62 },
  recorder: { x: 38, y: 76, w: 60, d: 18 },
  ask: 38,
  answer: 46,
  /** Bus lanes: one for every two rows of call cells. */
  lanes: 5,
} as const;

/** The bus route of lane k: from a leg of the page server to the rows it serves. */
export function laneRoute(k: number): [number, number][] {
  const { page, bank } = TAIL_LAYOUT;
  const pitch = (bank.w - 10) / TAIL.grid;
  const from = page.y + 6 + k * 6;
  const to = bank.y + 5 + (2 * k + 1) * pitch;
  const x0 = page.x + page.w + 3.2;
  const x1 = bank.x - 3.2;
  const dy = Math.abs(to - from);
  const knee = (x0 + x1) / 2 - dy / 2;
  return dy < 0.01
    ? [
        [x0, from],
        [x1, to],
      ]
    : [
        [x0, from],
        [knee, from],
        [knee + dy, to],
        [x1, to],
      ];
}
