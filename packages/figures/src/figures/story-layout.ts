/** World layout of the landing story, shared by the build and the live code. */
export const STORY_LAYOUT = {
  boardTop: 14,
  /** Request lane (to Postgres) and response lane (back to users), plan y. */
  reqY: 64.75,
  respY: 71.25,
  /** Plan x where the lanes start (the jack), meet the cache, and end (Postgres). */
  jackX: 43.2,
  cacheInX: 148.8,
  cacheOutX: 199.2,
  dbX: 226,
  /** The cache body on its footprint. */
  cache: { x: 152, y: 52, w: 44, d: 32, h: 5.5 },
  /** Offset from the footprint to its tray pocket (plan x, plan y, z). */
  home: [-33, 146, -8] as const,
  /** Lift height while the cache travels. */
  lift: 20,
  /** Pads under the cache legs, in pin order from pin 1 (counter-clockwise). */
  pads: 8,
} as const;
