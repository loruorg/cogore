export const start = { racks: 4, years: 4, util: 45, trillion: 1.4 };
export type Plan = typeof start;
export const checkpoint = 2; // Minutes while the job is stopped.
export function plan({ racks, years, util, trillion }: Plan) {
  const gpus = racks * 256;
  const mtbf = (years * 365 * 24 * 60) / gpus;
  // Independent exponential failures. A failure during recovery is excluded.
  // The mean time to finish T+C uninterrupted is M(exp((T+C)/M)-1).
  // Each failed attempt also costs 5 minutes to restart.
  const elapsed = (t: number) => (mtbf + 5) * Math.expm1((t + checkpoint) / mtbf);
  // Solve (1-T/M) exp((T+C)/M) = 1 by bisection.
  let low = 0,
    high = mtbf;
  for (let n = 0; n < 42; n++) {
    const mid = (low + high) / 2;
    if (Math.log1p(-mid / mtbf) + (mid + checkpoint) / mtbf > 0) low = mid;
    else high = mid;
  }
  const interval = Math.max(1, Math.round(low));
  const useful = (6 * 70e9 * trillion * 1e12) / (((gpus * 1e15 * util) / 100) * 60);
  const count = Math.floor(useful / interval);
  const tail = useful - count * interval;
  const minutes = count * elapsed(interval) + (tail > 0 ? elapsed(tail) : 0);
  const days = minutes / 1440;
  const cost = (minutes / 60) * gpus * 2;
  return { gpus, mtbf, interval, useful, days, cost, pass: days <= 14 && cost < 950000 };
}
