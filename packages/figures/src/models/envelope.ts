import type { Vec2 } from "../iso";
import { num } from "./format";

/**
 * Cryptography at scale: a service seals 20,000 records a second, and the key service allows
 * 10,000 calls a second. If each record calls the key service, half the calls are throttled.
 * With envelope keys the service asks for one data key every 5 minutes, keeps it in memory,
 * and seals the records itself: under one call a second.
 */
export const ENVELOPE = {
  records: 20_000,
  limit: 10_000,
  ttlSeconds: 300,
  /** Start: envelope keys. */
  start: true,
  /** Data key slots in the service cache, age cells per slot, record cells in the store. */
  slots: 4,
  ages: 6,
  cells: 24,
} as const;

export function envelope(on: boolean) {
  const calls = on ? 1 / ENVELOPE.ttlSeconds : ENVELOPE.records;
  const served = Math.min(calls, ENVELOPE.limit);
  return {
    mode: on ? "envelope" : "direct",
    calls,
    throttled: calls - served,
    /** Share of the records that get a seal. */
    sealed: on ? 1 : served / ENVELOPE.records,
  } as const;
}

/** Calls per second for the readout: "< 1" under one. */
export function callsText(calls: number, locale = "en"): string {
  return calls < 1 ? `< ${num(1, locale)}` : num(calls, locale);
}

/** Store cell k of the direct still frame: every second record is throttled, so not sealed. */
export const directFails = (k: number) => k % 2 === 1;

/** Age cells lit in the still frame of the current data key. */
export const STILL_AGE = 3;

/** World layout: entry, the service with its key cache, the key service, the record store. */
export const ENVELOPE_LAYOUT = {
  board: { w: 224, d: 108 },
  service: { x: 52, y: 28, w: 48, d: 48 },
  keys: { x: 140, y: 6, w: 36, d: 28 },
  store: { x: 136, y: 54, w: 70, d: 44 },
  input: 48,
  call: 36,
  answer: 44,
  write: 66,
} as const;

/** Plan rectangles of cache slot s: its key cell and its age cells. */
export function slotCells(s: number) {
  const { service } = ENVELOPE_LAYOUT;
  const y = service.y + 6 + s * 9.5;
  return {
    key: { x: service.x + 6, y, w: 6, d: 7 },
    age: (c: number) => ({ x: service.x + 15 + c * 4.6, y, w: 3.6, d: 7 }),
  };
}

/** Plan rectangle of store cell k: six columns, four rows. */
export function recordCell(k: number) {
  const { store } = ENVELOPE_LAYOUT;
  const pw = (store.w - 10) / 6;
  const pd = (store.d - 10) / 4;
  return {
    x: store.x + 5 + (k % 6) * pw,
    y: store.y + 5 + Math.floor(k / 6) * pd,
    w: pw - 1.4,
    d: pd - 1.4,
  };
}

const knee = (a: Vec2, b: Vec2, at: number): Vec2[] => {
  const dy = Math.abs(b[1] - a[1]);
  return dy < 0.01 ? [a, b] : [a, [at, a[1]], [at + dy, b[1]], b];
};

/** Routes: in from the entry, the call and the answer to the key service, the write to the store. */
export function envelopeRoutes() {
  const { service, keys, store } = ENVELOPE_LAYOUT;
  const sx = service.x + service.w + 3.2;
  return {
    input: [
      [33.2, ENVELOPE_LAYOUT.input],
      [service.x - 3.2, ENVELOPE_LAYOUT.input],
    ] as Vec2[],
    call: knee([sx, ENVELOPE_LAYOUT.call], [keys.x - 3.2, keys.y + 10], 110),
    answer: knee([sx, ENVELOPE_LAYOUT.answer], [keys.x - 3.2, keys.y + 18], 110),
    write: knee([sx, ENVELOPE_LAYOUT.write], [store.x - 3.2, store.y + 22], 112),
  };
}
