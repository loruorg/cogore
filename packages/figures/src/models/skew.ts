import type { Vec2 } from "../iso";

/**
 * Training and serving skew: the serving write path has an outage for a while. With two write
 * paths the updates in the outage are lost: 4 of 16 served features differ from training,
 * and no error shows. With one change feed, the serving reader saved its position in the log
 * (a checkpoint) and replays the backlog after the outage: 0 differ.
 */
export const SKEW = {
  features: 16,
  /** Start: two write paths. */
  start: false,
  /** Events in one cycle (one per feature), and the last ones that fall in the outage. */
  cycle: 16,
  outage: 4,
  /** Cells of the change feed strip. */
  cells: 20,
} as const;

export function skew(feed: boolean) {
  const lost = feed ? 0 : SKEW.outage;
  return { mode: feed ? "feed" : "two", differ: lost, features: SKEW.features } as const;
}

/** Event n updates feature n mod 16; the last four of each cycle fall in the outage. */
export const featureOf = (n: number) => n % SKEW.features;
export const inOutage = (n: number) => n % SKEW.cycle >= SKEW.cycle - SKEW.outage;

/** Served features that differ from training in the still frame of two write paths. */
export const differs = (f: number) => f >= SKEW.features - SKEW.outage;

/** World layout: source, the change feed strip, the training and serving stores, the model. */
export const SKEW_LAYOUT = {
  board: { w: 224, d: 112 },
  source: { x: 8, y: 40, w: 28, d: 32 },
  strip: { x: 56, y: 50, w: 124, d: 12 },
  training: { x: 186, y: 8, w: 30, d: 34 },
  serving: { x: 186, y: 64, w: 30, d: 36 },
  model: { x: 122, y: 90, w: 30, d: 14 },
  /** Plan x where the source and the strip's readers leave their sides. */
  tap: 22,
  reader: 176,
  feed: 56,
  /** The lane where the model reads the serving store. */
  look: 95,
} as const;

/** Plan rectangle of strip cell k. */
export function stripCell(k: number) {
  const { strip } = SKEW_LAYOUT;
  return { x: strip.x + 3 + k * 5.6, y: strip.y + 2, w: 4.6, d: strip.d - 4 };
}

/** Plan x of a reader pointer at cell k (its left edge). */
export const pointerX = (k: number) => stripCell(k).x + 0.3;

/** Plan rectangle of feature cell f on a store. */
export function featureCell(store: { x: number; y: number; w: number; d: number }, f: number) {
  const pw = (store.w - 6) / 4;
  const pd = (store.d - 6) / 4;
  return {
    x: store.x + 3 + (f % 4) * pw,
    y: store.y + 3 + Math.floor(f / 4) * pd,
    w: pw - 1,
    d: pd - 1,
  };
}

/** All routes on the board. */
export function skewRoutes() {
  const { source, strip, training: t, serving: s, model, tap, reader } = SKEW_LAYOUT;
  const tIn = t.y + t.d / 2 - 1;
  const sIn = s.y + s.d / 2 - 1;
  return {
    /** Two write paths: straight from the source to each store. */
    toTraining: [
      [tap, source.y - 3.2],
      [tap, t.y + 8],
      [t.x - 3.2, t.y + 8],
    ] as Vec2[],
    toServing: [
      [tap, source.y + source.d + 3.2],
      [tap, sIn + 6],
      [s.x - 3.2, sIn + 6],
    ] as Vec2[],
    /** One change feed: into the log, then a reader for each store. */
    toFeed: [
      [source.x + source.w + 3.2, SKEW_LAYOUT.feed],
      [strip.x - 3.2, SKEW_LAYOUT.feed],
    ] as Vec2[],
    trainingReader: [
      [reader, strip.y - 3.2],
      [reader, tIn + 6],
      [reader + 6, tIn],
      [t.x - 3.2, tIn],
    ] as Vec2[],
    servingReader: [
      [reader, strip.y + strip.d + 3.2],
      [reader, sIn - 6],
      [reader + 6, sIn],
      [s.x - 3.2, sIn],
    ] as Vec2[],
    toModel: [
      [s.x - 3.2, SKEW_LAYOUT.look],
      [model.x + model.w + 3.2, SKEW_LAYOUT.look],
    ] as Vec2[],
  };
}
