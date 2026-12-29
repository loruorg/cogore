import type { Vec2 } from "../iso";
import { num } from "./format";

/**
 * Distributed compute: embed 10,000,000 items on L4 GPUs. A step takes 4 ms plus 1 ms per item
 * in the batch, so one GPU does 200 items/s at batch 1 and 941 items/s at batch 64. The job
 * time is 1e7 / (GPUs x rate); the cost is GPUs x hours x 520 / 730 USD (an L4 host is
 * 520 USD a month). More GPUs finish sooner for the same cost; a bigger batch costs less.
 */
export const EMBED = {
  items: 10_000_000,
  gpus: [1, 2, 4] as const,
  start: 1,
  batches: [1, 64] as const,
  /** Start batch: 64. */
  batch: 1,
  baseMs: 4,
  perItemMs: 1,
  hostUsd: 520,
  hoursPerMonth: 730,
  /** Cells of the queue and of the result store, and GPU slots on the board. */
  cells: 20,
  slots: 4,
} as const;

export function embed(gpuIndex: number, batchIndex: number) {
  const gpus = EMBED.gpus[Math.max(0, Math.min(EMBED.gpus.length - 1, gpuIndex))] ?? 2;
  const batch = EMBED.batches[batchIndex ? 1 : 0];
  const stepMs = EMBED.baseMs + EMBED.perItemMs * batch;
  const perGpu = (batch * 1000) / stepMs;
  const seconds = EMBED.items / (gpus * perGpu);
  const hours = seconds / 3600;
  return {
    gpus,
    batch,
    stepMs,
    perGpu,
    seconds,
    hours,
    cost: (gpus * hours * EMBED.hostUsd) / EMBED.hoursPerMonth,
    /** Share of each step the GPU computes. */
    busy: (EMBED.perItemMs * batch) / stepMs,
  };
}

/** A job time in hours with one decimal from one hour, else in whole minutes. */
export function embedTime(seconds: number, locale = "en"): string {
  if (seconds >= 3600) return `${num(seconds / 3600, locale, 1)} h`;
  return `${num(seconds / 60, locale)} min`;
}

/** The heat value the live code writes for a share (the same steps as `heat`). */
export function embedHeat(value: number): string {
  return (Math.round(Math.max(0, Math.min(1, value)) * 25) / 25).toFixed(2);
}

/** World layout: the job queue, four GPU card slots in a column, the result store. */
export const EMBED_LAYOUT = {
  board: { w: 224, d: 110 },
  queue: { x: 10, y: 26, w: 34, d: 60 },
  store: { x: 176, y: 26, w: 34, d: 60 },
  card: { x: 90, w: 36, d: 20, first: 7, pitch: 25 },
  /** Legs of the queue and the store, one per slot. */
  legs: [41, 51, 61, 71] as const,
} as const;

/** Plan y of the center of card slot i. */
export const cardY = (i: number) =>
  EMBED_LAYOUT.card.first + i * EMBED_LAYOUT.card.pitch + EMBED_LAYOUT.card.d / 2;

/** Plan rectangle of cell k of a store: two columns of ten, from the front. */
export function storeCell(at: { x: number; y: number; w: number; d: number }, k: number) {
  const pw = (at.w - 10) / 2;
  const pd = (at.d - 8) / 10;
  const row = 9 - Math.floor(k / 2);
  return { x: at.x + 5 + (k % 2) * pw, y: at.y + 4 + row * pd, w: pw - 1.2, d: pd - 1 };
}

/** From the queue to card i: the 45 degree legs start just after the queue. */
export function cardIn(i: number): Vec2[] {
  const { queue, card, legs } = EMBED_LAYOUT;
  const a: Vec2 = [queue.x + queue.w + 3.2, legs[i] ?? 41];
  const b: Vec2 = [card.x - 3.2, cardY(i)];
  const dy = Math.abs(b[1] - a[1]);
  const knee = queue.x + queue.w + 8;
  return dy < 0.01 ? [a, b] : [a, [knee, a[1]], [knee + dy, b[1]], b];
}

/** From card i to the store: the 45 degree legs end just before the store. */
export function cardOut(i: number): Vec2[] {
  const { store, card, legs } = EMBED_LAYOUT;
  const a: Vec2 = [card.x + card.w + 3.2, cardY(i)];
  const b: Vec2 = [store.x - 3.2, legs[i] ?? 41];
  const dy = Math.abs(b[1] - a[1]);
  const end = store.x - 8;
  return dy < 0.01 ? [a, b] : [a, [end - dy, a[1]], [end, b[1]], b];
}
