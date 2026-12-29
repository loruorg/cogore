// Each request holds K groups of 1,024 tokens. Each token needs 128 KiB of KV data.
export const lengths = [12, 7, 2, 8, 5, 1, 6, 3, 1];
export function assign(byLength: boolean) {
  const slots = Array<number>(12).fill(0);
  const sums = [0, 0, 0];
  const queue = byLength ? [...lengths].sort((a, b) => b - a) : lengths;
  queue.forEach((size, i) => {
    const gpu = byLength ? sums.indexOf(Math.min(...sums)) : i % 3;
    slots[slots.indexOf(0, gpu * 4)] = size;
    sums[gpu] = (sums[gpu] ?? 0) + size;
  });
  return slots;
}
export function measure(slots: readonly number[]) {
  const lanes = [0, 1, 2].map((i) => {
    const group = slots.slice(i * 4, i * 4 + 4);
    const kv = group.reduce((a, b) => a + b, 0);
    const count = group.filter(Boolean).length;
    // One TiB/s of sustained bandwidth, 4 ms of shared work and 120 us per sequence.
    const time = count ? 4 + (kv * 1000) / 8192 + count * 0.12 : 0;
    return { group, kv, count, time };
  });
  const peak = Math.max(...lanes.map((g) => g.time));
  const mean = lanes.reduce((n, g) => n + g.time, 0) / 3;
  return { lanes, peak, idle: 1 - mean / peak, slow: lanes.findIndex((g) => g.time === peak) };
}
export function swap(slots: number[], a: number, b: number) {
  const first = slots[a] ?? 0;
  slots[a] = slots[b] ?? 0;
  slots[b] = first;
}
