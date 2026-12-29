import type { Vec2 } from "../iso";
import { num } from "./format";

/**
 * Data pipelines: a batch job moves 1 TB from a source store to a sink store. Each worker
 * has one network card of 1,000 Mbps (125 MB/s), and the cards are the limit, so the time
 * is 1,000,000 MB / (workers x 125 MB/s): 2.2 h for one worker, 17 min for eight.
 */
export const BATCH = {
  workers: [1, 2, 4, 8] as const,
  start: 1,
  cardMbps: 1000,
  totalMb: 1_000_000,
  /** Blocks of the source and the sink: two rows of 20, 25 GB each. */
  blocks: 40,
  rows: 2,
  /** Worker sockets on the board. */
  sockets: 8,
} as const;

export function batch(index: number) {
  const i = Math.max(0, Math.min(BATCH.workers.length - 1, index));
  const workers = BATCH.workers[i] ?? 2;
  const mbPerSecond = BATCH.cardMbps / 8;
  return { workers, mbPerSecond, seconds: BATCH.totalMb / (workers * mbPerSecond) };
}

/** A job time in hours with one decimal from one hour, else in whole minutes. */
export function jobTime(seconds: number, locale = "en"): string {
  if (seconds >= 3600) return `${num(seconds / 3600, locale, 1)} h`;
  return `${num(seconds / 60, locale)} min`;
}

/** World layout: the source store at the back, eight worker sockets in a row, the sink in front. */
export const BATCH_LAYOUT = {
  board: { w: 214, d: 106 },
  source: { x: 46, y: 8, w: 154, d: 16 },
  sink: { x: 46, y: 82, w: 154, d: 16 },
  worker: { y: 40, w: 13, d: 26 },
  /** The network card block on each worker, from the worker's front end. */
  card: { w: 9, d: 7, h: 2.6 },
} as const;

/** Plan x of the center of worker socket i: one under each eighth of the stores. */
export function workerX(i: number): number {
  const { source } = BATCH_LAYOUT;
  return source.x + 4 + ((i + 0.5) * (source.w - 8)) / BATCH.sockets;
}

/** Plan position of block i on a store: two rows of 20, from the left. */
export function blockCell(store: { x: number; y: number; w: number; d: number }, i: number) {
  const per = BATCH.blocks / BATCH.rows;
  const pw = (store.w - 8) / per;
  const pd = (store.d - 6) / BATCH.rows;
  const col = i % per;
  const row = Math.floor(i / per);
  return { x: store.x + 4 + col * pw, y: store.y + 3 + row * pd, w: pw - 1, d: pd - 1 };
}

/** From the source to worker i, straight along y. */
export function inRoute(i: number): Vec2[] {
  const { source, worker } = BATCH_LAYOUT;
  const x = workerX(i);
  return [
    [x, source.y + source.d + 3.2],
    [x, worker.y - 3.2],
  ];
}

/** From worker i to the sink, straight along y. */
export function outRoute(i: number): Vec2[] {
  const { sink, worker } = BATCH_LAYOUT;
  const x = workerX(i);
  return [
    [x, worker.y + worker.d + 3.2],
    [x, sink.y - 3.2],
  ];
}
