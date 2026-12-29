import type { Vec2 } from "../iso";

/**
 * Cost: a service runs on small hosts with one vCPU each, at 6 USD a month. Each request needs
 * CPU time: 1 ms on the Node API, 0.3 ms on a fast API. A host is kept at 70% use, so it
 * takes 0.7 x 1000 / cpu ms requests a second (700 on Node, 2,333 on the fast API). The bill
 * is the number of hosts times 6 USD.
 */
export const BILL = {
  loads: [500, 1500, 3000, 6000] as const,
  start: 1,
  runtimes: [
    { key: "node", cpuMs: 1 },
    { key: "fast", cpuMs: 0.3 },
  ] as const,
  /** Start runtime: Node. */
  runtime: 0,
  target: 0.7,
  hostUsd: 6,
  sockets: 10,
} as const;

export function bill(loadIndex: number, runtime: number) {
  const load = BILL.loads[Math.max(0, Math.min(BILL.loads.length - 1, loadIndex))] ?? 1500;
  const run = BILL.runtimes[runtime ? 1 : 0];
  const capacity = (BILL.target * 1000) / run.cpuMs;
  const hosts = Math.ceil(load / capacity);
  return {
    load,
    runtime: run.key,
    cpuMs: run.cpuMs,
    capacity,
    hosts,
    cost: hosts * BILL.hostUsd,
    /** Share of each host's CPU in use. */
    use: load / ((hosts * 1000) / run.cpuMs),
  };
}

/** The heat value the live code writes for a share (the same steps as `heat`). */
export function billHeat(value: number): string {
  return (Math.round(Math.max(0, Math.min(1, value)) * 25) / 25).toFixed(2);
}

/** World layout: entry, balancer, a bus with ten host sockets in two rows, the bill meter. */
export const BILL_LAYOUT = {
  board: { w: 224, d: 108 },
  balancer: { x: 52, y: 38, w: 22, d: 20 },
  host: { w: 16, d: 16, x0: 86, pitch: 24, rows: [18, 62] as const },
  meter: { x: 84, y: 88, w: 120, d: 12 },
  /** The bus row between the two rows of sockets. */
  bus: 48,
  ask: 44,
  answer: 52,
} as const;

/** Socket i: row i % 2 (back, front), column i / 2, so the hosts fill next to the balancer. */
export function socket(i: number): { x: number; y: number; row: number } {
  const { host } = BILL_LAYOUT;
  const row = i % 2;
  const col = Math.floor(i / 2);
  return { x: host.x0 + col * host.pitch, y: host.rows[row] ?? 18, row };
}

/** The route of a request from the balancer along the bus and up or down to socket i. */
export function busRoute(i: number): Vec2[] {
  const { balancer, host, bus } = BILL_LAYOUT;
  const at = socket(i);
  const x = at.x + host.w / 2;
  const edge = at.row === 0 ? at.y + host.d + 3.2 : at.y - 3.2;
  return [
    [balancer.x + balancer.w + 3.2, bus],
    [x, bus],
    [x, edge],
  ];
}

/** Plan center of coin cell k on the meter. */
export function coinAt(k: number): Vec2 {
  const { meter } = BILL_LAYOUT;
  const pitch = (meter.w - 8) / BILL.sockets;
  return [meter.x + 4 + (k + 0.5) * pitch, meter.y + meter.d / 2];
}
