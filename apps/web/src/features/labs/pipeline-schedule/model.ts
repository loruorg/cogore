export type Mode = "flush" | "alternate" | "split";
export interface Slot {
  batch: number;
  layer: number;
  back: boolean;
  start: number;
}
// Four equal stages. A full pass through one stage costs 2 ms in either
// direction. Interleaving places virtual stages 0 and 4 on the same GPU.
export function schedule(count: number, mode: Mode) {
  const p = 4,
    v = mode === "split" ? 2 : 1;
  if (count < 1 || !Number.isInteger(count) || (v === 2 && count % p))
    throw new RangeError("Use groups of four for interleaving.");
  const work = Array.from({ length: p }, (_, r) => {
    const queue: Omit<Slot, "start">[] = [];
    const add = (i: number, back: boolean) => {
      const k = Math.floor(i / p) % v;
      const batch = Math.floor(i / (p * v)) * p + (i % p);
      queue.push({ batch, layer: r + (back ? v - 1 - k : k) * p, back });
    };
    const n = count * v;
    const warm = Math.min(n, mode === "flush" ? n : (p - 1 - r) * v + (v - 1) * p);
    for (let i = 0; i < warm; i++) add(i, false);
    for (let i = warm; i < n; i++) {
      add(i, false);
      add(i - warm, true);
    }
    for (let i = n - warm; i < n; i++) add(i, true);
    return { queue, row: [] as Slot[], live: 0 };
  });
  // completed[b] counts passes. All decisions for a slot see the same snapshot.
  const completed = Array<number>(count).fill(0);
  let time = 0,
    peak = 0;
  while (work.some((w) => w.queue.length)) {
    const ready = work.filter(({ queue }) => {
      const s = queue[0];
      return s && completed[s.batch] === (s.back ? 2 * p * v - 1 - s.layer : s.layer);
    });
    if (!ready.length) throw new Error("Schedule deadlock");
    for (const w of ready) {
      const s = w.queue.shift();
      if (!s) continue;
      completed[s.batch] = (completed[s.batch] ?? 0) + 1;
      w.row.push({ ...s, start: time });
      w.live += s.back ? -1 : 1;
      peak = Math.max(peak, w.live / v);
    }
    time++;
  }
  return {
    rows: work.map((w) => w.row),
    time,
    ms: (time * 2) / v,
    idle: 1 - (2 * count * v) / time,
    peak,
  };
}
