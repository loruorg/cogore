import type { Vec2 } from "../iso";

/**
 * Deployment: a new build has a fault. A canary sends 5% of the traffic to it; health checks
 * every 5 s fail 3 times (15 s), and the balancer takes it out. All at once, every server runs
 * the bad build: all requests fail until the checks take them out and the old build boots
 * again (90 s).
 */
export const CANARY = {
  rate: 1000,
  share: 0.05,
  checkS: 5,
  strikes: 3,
  bootS: 90,
  servers: 5,
  /** The server that gets the new build first. */
  canary: 4,
  start: true,
} as const;

export function canary(on: boolean) {
  const detect = CANARY.checkS * CANARY.strikes;
  const share = on ? CANARY.share : 1;
  const seconds = on ? detect : detect + CANARY.bootS;
  return { on, share, seconds, failed: Math.round(CANARY.rate * share * seconds) };
}

/** World layout: users, the balancer, five servers in a column. */
export const CANARY_LAYOUT = {
  board: { w: 222, d: 116 },
  lb: { x: 44, y: 28, w: 30, d: 60 },
  server: { x: 150, w: 36, d: 15 },
  in: 54,
  out: 62,
} as const;

/** Plan y of the middle of server k. */
export function serverY(k: number): number {
  return 12 + k * 21.5;
}

/** Plan y of the balancer leg for server k. */
export function lbLeg(k: number): number {
  const { lb } = CANARY_LAYOUT;
  return lb.y + 8 + k * ((lb.d - 16) / (CANARY.servers - 1));
}

/** The route from the balancer to server k. */
export function serverRoute(k: number): Vec2[] {
  const { lb, server } = CANARY_LAYOUT;
  const a: Vec2 = [lb.x + lb.w + 3.2, lbLeg(k)];
  const b: Vec2 = [server.x - 3.2, serverY(k)];
  const dy = Math.abs(b[1] - a[1]);
  if (dy < 0.01) return [a, b];
  const knee = b[0] - dy - 10;
  return [a, [knee, a[1]], [knee + dy, b[1]], b];
}
