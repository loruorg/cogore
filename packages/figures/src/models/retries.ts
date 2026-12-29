import { octiRoute, TOP } from "../figures/layouts";
import { type Camera, project, type Vec2 } from "../iso";
import { pathOf } from "../svg";

/**
 * A retry storm. Eight clients call a service once a second each. At 1 s the service crashes
 * and is down for 1.2 s: every open call fails at once, and so does every call while it is
 * down. Each failed call is sent again after a backoff of 1 s, 2 s, 4 s (up to `retries`
 * times). With no jitter the clients that failed together retry together: waves of load hit
 * the service just as it comes back. Full jitter picks each delay at random below the backoff,
 * so the same retries spread out.
 */
export const RETRY = {
  clients: 8,
  period: 1,
  crashAt: 1,
  downFor: 1.2,
  base: 1,
  bin: 0.25,
  horizon: 7,
  maxRetries: 3,
  start: 3,
} as const;

export interface Call {
  t: number;
  client: number;
  attempt: number;
  ok: boolean;
}

/** A seeded random source (the same one every run, so the figure is stable). */
function seeded(seed: number) {
  let state = seed;
  return () => {
    state = (state * 16807) % 2147483647;
    return state / 2147483647;
  };
}

const down = (t: number) => t >= RETRY.crashAt && t < RETRY.crashAt + RETRY.downFor;

/** Every call in the run, in time order. */
export function retryCalls(retries: number, jitter: boolean): Call[] {
  const random = seeded(17);
  const calls: Call[] = [];
  const failAt = (t: number, client: number, attempt: number) => {
    if (attempt >= retries) return;
    const backoff = RETRY.base * 2 ** attempt;
    const send = t + (jitter ? random() * backoff : backoff);
    if (send >= RETRY.horizon) return;
    const ok = !down(send);
    calls.push({ t: send, client, attempt: attempt + 1, ok });
    if (!ok) failAt(send, client, attempt + 1);
  };
  for (let client = 0; client < RETRY.clients; client++) {
    // The crash breaks the call each client has open.
    failAt(RETRY.crashAt, client, 0);
    for (let k = 0; ; k++) {
      const t = (client / RETRY.clients + k) * RETRY.period;
      if (t >= RETRY.horizon) break;
      const ok = !down(t);
      calls.push({ t, client, attempt: 0, ok });
      if (!ok) failAt(t, client, 0);
    }
  }
  return calls.sort((a, b) => a.t - b.t || a.client - b.client);
}

/** Calls per time bin, as a multiple of the normal load. */
export function retryLoad(calls: readonly Call[]): number[] {
  const bins = Math.round(RETRY.horizon / RETRY.bin);
  const normal = (RETRY.clients * RETRY.bin) / RETRY.period;
  const counts = new Array<number>(bins).fill(0);
  for (const call of calls) {
    const i = Math.floor(call.t / RETRY.bin);
    if (i >= 0 && i < bins) counts[i] = (counts[i] ?? 0) + 1;
  }
  return counts.map((count) => count / normal);
}

export function retryPeak(retries: number, jitter: boolean): number {
  return Math.max(...retryLoad(retryCalls(retries, jitter)));
}

/** World layout: clients on the left, the service, and a recorder panel with one bar per bin. */
export const RETRY_LAYOUT = {
  board: { w: 224, d: 140 },
  client: { x: 8, w: 22, d: 11, y: (i: number) => 9 + i * 15.5 },
  service: { x: 96, y: 40, w: 44, d: 56 },
  /** The recorder: a panel standing along y, bars on its +x face. */
  panel: { x: 202, y0: 14, y1: 126, z: 2, h: 34, unit: 3.4 },
} as const;

/** Leg y of client i on the service's left side. */
export function serviceLeg(i: number): number {
  const { service } = RETRY_LAYOUT;
  return service.y + 6 + (i * (service.d - 12)) / (RETRY.clients - 1);
}

export function retryRoute(i: number): Vec2[] {
  const { client, service } = RETRY_LAYOUT;
  const y = client.y(i) + client.d / 2;
  return octiRoute([client.x + client.w + 3.2, y], [service.x - 3.2, serviceLeg(i)], 50);
}

/** The bar of bin k at a load (a multiple of normal), on the recorder face. */
export function barPath(cam: Camera, k: number, load: number): string {
  const { panel } = RETRY_LAYOUT;
  const bins = Math.round(RETRY.horizon / RETRY.bin);
  const span = (panel.y1 - panel.y0 - 4) / bins;
  const u = panel.y0 + 2 + k * span;
  const base = TOP + panel.z + 2;
  const top = base + Math.min(panel.h - 4, Math.max(0, load) * panel.unit);
  const x = panel.x + 2.4;
  if (top - base < 0.05) return "";
  return pathOf(
    [
      [u, base],
      [u + span - 1, base],
      [u + span - 1, top],
      [u, top],
    ].map(([y, z]) => project(cam, [x, y as number, z as number])),
    true,
  );
}
