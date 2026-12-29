/** Rack power: two feeds, each one rated 2.5 kW. */
export const RACK = {
  servers: 8,
  feedLimitW: 2500,
  minW: 150,
  maxW: 450,
  stepW: 50,
  startW: 300,
} as const;

/** Watts on each feed. With one feed off, the other carries everything; over its limit it trips. */
export function rackFeeds(wattsPerServer: number, aOn: boolean, bOn = true) {
  const total = wattsPerServer * RACK.servers;
  const live = (aOn ? 1 : 0) + (bOn ? 1 : 0);
  const each = live ? total / live : 0;
  const tripped = live > 0 && each > RACK.feedLimitW;
  return {
    total,
    a: aOn && !tripped ? each : 0,
    b: bOn && !tripped ? each : 0,
    tripped: tripped || live === 0,
    share: each / RACK.feedLimitW,
  };
}
