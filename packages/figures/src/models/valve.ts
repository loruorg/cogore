import { octiRoute } from "../figures/layouts";
import type { Vec2 } from "../iso";

/**
 * Backpressure: a producer sends 1,200 jobs/s, the workers finish 1,000 jobs/s. A bounded
 * buffer with a valve turns the extra 200 away. A bigger buffer turns away the same share and
 * only makes the last job wait longer: wait = buffer / service rate.
 */
export const VALVE = {
  arrive: 1200,
  serve: 1000,
  sizes: [100, 1000, 10_000, 100_000] as const,
  start: 1,
  /** Cells on the front of one buffer module. */
  cells: 12,
} as const;

export function valve(index: number) {
  const size = VALVE.sizes[Math.max(0, Math.min(VALVE.sizes.length - 1, index))] ?? 1000;
  return {
    size,
    /** Modules in the stack: one per power of ten from 100. */
    modules: Math.round(Math.log10(size)) - 1,
    waitMs: (size / VALVE.serve) * 1000,
    rejected: Math.max(0, (VALVE.arrive - VALVE.serve) / VALVE.arrive),
  };
}

/** World layout. */
export const VALVE_LAYOUT = {
  board: { w: 224, d: 116 },
  producer: { x: 10, y: 40, w: 32, d: 36 },
  gate: { x: 64, y: 47, w: 22, d: 22 },
  buffer: { x: 108, y: 38, w: 46, d: 38, h: 4, gap: 1.4 },
  worker: { x: 180, w: 30, d: 24, rows: [38, 78] as const },
  lane: 58,
  outs: [52, 64] as const,
} as const;

/** The routes from the buffer to the two workers. */
export function valveRoutes(): Vec2[][] {
  const { buffer, worker } = VALVE_LAYOUT;
  return VALVE_LAYOUT.outs.map((y, i) =>
    octiRoute(
      [buffer.x + buffer.w + 3.2, y],
      [worker.x - 3.6, worker.rows[i] ?? y],
      buffer.x + buffer.w + 8,
    ),
  );
}
