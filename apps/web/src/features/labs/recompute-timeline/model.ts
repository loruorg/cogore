// Each block keeps a 1 GB input. The workspace for its intermediate
// activations can be freed after forward and rebuilt just before backward.
export const blocks = [
  { gb: 4, ms: 3 },
  { gb: 2, ms: 2 },
  { gb: 5, ms: 2 },
  { gb: 3, ms: 5 },
  { gb: 2, ms: 1 },
  { gb: 4, ms: 3 },
];
export function trace(mask: number) {
  let time = 0,
    live = 0,
    peak = 0,
    extra = 0;
  const phases: {
    start: number;
    duration: number;
    gb: number;
    index: number;
    kind: "forward" | "redo" | "backward";
  }[] = [];
  const add = (duration: number, index: number, kind: "forward" | "redo" | "backward") => {
    phases.push({ start: time, duration, gb: live, index, kind });
    time += duration;
    peak = Math.max(peak, live);
  };
  blocks.forEach(({ gb, ms }, i) => {
    live += 1 + gb;
    add(ms, i, "forward");
    if (mask & (1 << i)) live -= gb;
  });
  for (const [i, { gb, ms }] of [...blocks.entries()].reverse()) {
    if (mask & (1 << i)) {
      live += gb;
      add(ms, i, "redo");
      extra += ms;
    }
    add(2 * ms, i, "backward");
    live -= gb + 1;
  }
  return { time, peak, extra, phases };
}
export const best = Math.min(
  ...Array.from({ length: 1 << blocks.length }, (_, mask) => trace(mask))
    .filter((v) => v.peak <= 16)
    .map((v) => v.extra),
);
