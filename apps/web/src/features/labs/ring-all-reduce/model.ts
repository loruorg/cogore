/** Four equal chunks. Each rank sends one chunk per round. The comparison
 * tree reduces and broadcasts a full buffer on each level, with no overlap. */
export function costs(bytes: number, ranks = 4, latency = 3e-6, bandwidth = 50e9) {
  const transfer = bytes / bandwidth;
  return {
    ring: 2 * (ranks - 1) * (latency + transfer / ranks),
    tree: 2 * Math.log2(ranks) * (latency + transfer),
    sent: (2 * (ranks - 1) * bytes) / ranks,
  };
}
export function chunk(step: number) {
  const rank = step % 4;
  const count = Math.min(4, step + 1);
  const total = (count * (count + 1)) / 2;
  const full = Array.from({ length: Math.max(0, step - 2) }, (_, i) => (3 + i) % 4);
  return { rank, total, full, from: (rank + 3) % 4, reduce: step <= 3 };
}
