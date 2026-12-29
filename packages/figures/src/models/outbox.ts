import type { Vec2 } from "../iso";

/**
 * Transactions: a service saves each order and must also send an event about it. Without an
 * outbox it writes the row, then sends the event; a crash between the two steps leaves a row
 * with no event. With an outbox, the row and an event row commit in one transaction, and a
 * publisher sends the events from the outbox, so a crash loses none.
 */
export const OUTBOX = {
  orders: 10,
  /** Orders after which the service crashes, between the commit and the send. */
  crashes: [3, 7] as const,
  start: true,
  /** One commit waits for one write to disk. */
  fsyncMs: 0.4,
} as const;

export const crashesAfter = (k: number) => (OUTBOX.crashes as readonly number[]).includes(k);

/** Counts after the first `done` orders. */
export function outbox(on: boolean, done: number = OUTBOX.orders) {
  const n = Math.max(0, Math.min(OUTBOX.orders, done));
  let lost = 0;
  for (let k = 0; k < n; k++) if (!on && crashesAfter(k)) lost += 1;
  return { on, orders: n, events: n - lost, lost };
}

/** World layout: order entry, service, database (orders and outbox tables), publisher, broker. */
export const OUTBOX_LAYOUT = {
  board: { w: 226, d: 112 },
  service: { x: 46, y: 30, w: 30, d: 30 },
  db: { x: 92, y: 16, w: 58, d: 58 },
  publisher: { x: 168, y: 18, w: 30, d: 24 },
  broker: { x: 160, y: 74, w: 48, d: 26 },
  in: 45,
  commit: 45,
  read: 30,
  /** The direct lane from the service to the broker, along the front. */
  direct: 87,
  directX: 61,
  feedX: 183,
} as const;

/** Plan rectangle of row k in the orders table (side 0) or the outbox table (side 1). */
export function tableCell(side: 0 | 1, k: number) {
  const { db } = OUTBOX_LAYOUT;
  const x = db.x + 7 + side * 25 + (k % 2) * 10;
  const y = db.y + 7 + Math.floor(k / 2) * 9.2;
  return { x, y, w: 8, d: 7.6 };
}

/** Plan rectangle of event cell k in the broker. */
export function brokerCell(k: number) {
  const { broker } = OUTBOX_LAYOUT;
  return {
    x: broker.x + 6 + (k % 5) * 7.6,
    y: broker.y + 5 + Math.floor(k / 5) * 8.4,
    w: 6,
    d: 6.8,
  };
}

/** The lanes of the outbox board, in plan points. */
export function outboxLanes(): Record<"in" | "commit" | "read" | "feed" | "direct", Vec2[]> {
  const { service: s, db, publisher: p, broker: b } = OUTBOX_LAYOUT;
  return {
    in: [
      [33.2, OUTBOX_LAYOUT.in],
      [s.x - 3.2, OUTBOX_LAYOUT.in],
    ],
    commit: [
      [s.x + s.w + 3.2, OUTBOX_LAYOUT.commit],
      [db.x - 3.2, OUTBOX_LAYOUT.commit],
    ],
    read: [
      [db.x + db.w + 3.2, OUTBOX_LAYOUT.read],
      [p.x - 3.2, OUTBOX_LAYOUT.read],
    ],
    feed: [
      [OUTBOX_LAYOUT.feedX, p.y + p.d + 3.2],
      [OUTBOX_LAYOUT.feedX, b.y - 3.2],
    ],
    direct: [
      [OUTBOX_LAYOUT.directX, s.y + s.d + 3.2],
      [OUTBOX_LAYOUT.directX, OUTBOX_LAYOUT.direct],
      [b.x - 3.2, OUTBOX_LAYOUT.direct],
    ],
  };
}
