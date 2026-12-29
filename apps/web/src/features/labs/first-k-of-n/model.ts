export const base = [5, 7, 6, 9, 8, 10];
export const needed = 4;
const stallMs = 24;
export function read(n: number, delayed: number) {
  const replies = base.slice(0, n).map((ms, i) => ms + ((delayed >> i) & 1) * stallMs);
  const fourth = [...replies].sort((a, b) => a - b)[needed - 1] ?? Infinity;
  return { replies, fourth };
}
// Sum the probabilities of all stall patterns. Each healthy node stalls independently.
// A forced stall replaces that node's random event.
export function race(n: number, delayed: number, p = 0.03) {
  const distribution = [];
  for (let mask = 0; mask < 2 ** n; mask++) {
    let probability = 1;
    for (let i = 0; i < n; i++) probability *= (mask >> i) & 1 ? p : 1 - p;
    distribution.push({ time: read(n, mask | delayed).fourth, probability });
  }
  let cumulative = 0,
    p99 = Infinity;
  for (const { time, probability } of distribution.sort((a, b) => a.time - b.time)) {
    cumulative += probability;
    if (cumulative >= 0.99) {
      p99 = time;
      break;
    }
  }
  return { ...read(n, delayed), p99 };
}
