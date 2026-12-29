import type { MessageKey } from "../../lib/i18n-core";
import type { Sample } from "./vocabulary";
export const budget = 270_000_000_000;
export const par = 1.45;
export const knobs = {
  width: [32, 64, 96, 128],
  layers: [1, 2, 3, 4],
  heads: [1, 2, 4],
  context: [16, 32, 64],
  batch: [4, 8, 16],
  rate: [0.001, 0.002, 0.004, 0.008, 0.012, 0.02, 0.04, 0.1, 0.35],
  warmup: [0, 5, 10, 20],
  decay: [0, 0.01, 0.1, 0.3],
};
export type Knob = keyof typeof knobs;
export const fields = Object.keys(knobs) as Knob[];
export type Config = Record<Knob, number> & { seed: number };
export const defaults: Config = {
  width: 32,
  layers: 2,
  heads: 2,
  context: 32,
  batch: 8,
  rate: 0.008,
  warmup: 5,
  decay: 0.1,
  seed: 42,
};
export const presets: Config[] = [
  defaults,
  { ...defaults, layers: 1, context: 16, heads: 4 },
  { ...defaults, width: 96, layers: 3, heads: 4 },
];
export const lessons: Record<Knob, string> = {
  width: "width-scaling-and-mup",
  layers: "residual-paths-and-depth",
  heads: "multi-head-variants",
  context: "attention-masks",
  batch: "batch-size-and-noise",
  rate: "adamw",
  warmup: "learning-rate-schedules",
  decay: "weight-decay-and-clipping",
};

export function plan({ width, layers, context, batch }: Config) {
  const parameters = width * (32 + 10 * layers * width);
  const cost = 6 * context * batch * (parameters + layers * width * (context + 1));
  const steps = Math.floor(budget / cost);
  return { parameters, steps, cost, tokens: steps * context * batch };
}

export type Run = { config: Config; score: number };
export type Point = [fraction: number, loss: number];
export type RecordRun = Run & { curve: Point[]; sample: string };
export const scoreText = (loss: number) => loss.toFixed(3);

// Mixed radix fits the eight choices into three bytes. Preserve the exact f32 score.
export function encode(run: Run) {
  const bytes = new Uint8Array(12);
  const data = new DataView(bytes.buffer);
  let index = 0;
  for (const key of fields) {
    const at = knobs[key].indexOf(run.config[key]);
    if (at < 0) throw new RangeError(key);
    index = index * knobs[key].length + at;
  }
  data.setUint32(0, 0x01000000 + index);
  data.setUint32(4, run.config.seed);
  data.setFloat32(8, run.score);
  return btoa(String.fromCharCode(...bytes))
    .replaceAll("+", "-")
    .replaceAll("/", "_");
}

export function decode(code: string | null): Run | undefined {
  if (!code || !/^[\w-]{16}$/u.test(code)) return;
  const bytes = Uint8Array.from(atob(code.replaceAll("-", "+").replaceAll("_", "/")), (c) =>
    c.charCodeAt(0),
  );
  const data = new DataView(bytes.buffer);
  let index = data.getUint32(0) - 0x01000000;
  const seed = data.getUint32(4);
  const score = data.getFloat32(8);
  if (!seed || !(score > 0 && score < 100) || index < 0) return;
  const config = { ...defaults, seed };
  for (const key of [...fields].reverse()) {
    const values = knobs[key];
    const value = values[index % values.length];
    if (value === undefined) return;
    config[key] = value;
    index = Math.floor(index / values.length);
  }
  if (index === 0) return { config, score };
}
// Compare the cost of one update with the cheapest and most expensive choices.
// Log space makes a doubling of cost occupy the same distance at every scale.
const cheapest = plan({ ...defaults, layers: 1, context: 16, batch: 4 }).cost;
const dearest = plan({ ...defaults, width: 128, layers: 4, context: 64, batch: 16 }).cost;
export function stepShare(cost: number) {
  return (1 + Math.log2(cost / cheapest)) / (2 + Math.log2(dearest / cheapest));
}

type Advice = {
  reason: MessageKey;
  button: MessageKey;
  next: Config;
};

export function suggestion(c: Config, score: number): Advice {
  const tryWith = (reason: MessageKey, button: MessageKey, change: Partial<Config>) => ({
    reason,
    button,
    next: { ...c, ...change },
  });
  if (c.rate >= 0.02) return tryWith("train.peaked", "train.tryRate", { rate: 0.008 });
  if (plan(c).steps < 1000) {
    if (c.width > 32) {
      const width = c.width === 96 ? 64 : c.width / 2;
      return tryWith("train.costStep", width * 2 === c.width ? "train.half" : "train.tryWidth", {
        width,
      });
    }
    if (c.layers > 2) return tryWith("train.costStep", "train.tryLayers", { layers: 2 });
  }
  if (c.rate <= 0.002) return tryWith("train.cautious", "train.tryRate", { rate: 0.008 });
  if (c.context === 16) return tryWith("train.short", "train.tryContext", { context: 32 });
  if (score <= par)
    return tryWith("train.fixedOrder", "train.trySeed", {
      seed: c.seed === 4294967295 ? 1 : c.seed + 1,
    });
  if (c.batch === 16) return tryWith("train.updateSize", "train.tryBatch", { batch: 8 });
  if (c.heads < 4)
    return tryWith(c.heads === 1 ? "train.oneHead" : "train.headLimit", "train.tryHeads", {
      heads: 4,
    });
  return tryWith(c.warmup ? "train.warming" : "train.noWarmup", "train.tryWarmup", {
    warmup: c.warmup === 5 ? 10 : 5,
  });
}

export type Command =
  | { kind: "start"; config: Config }
  | { kind: "preview"; config: Config; id: number }
  | { kind: "pause" | "resume" }
  | { kind: "write"; prompt: string; temp: number; seed: number };
export type Tick = {
  step: number;
  loss: number;
  norm: number;
  rate: number;
  speed: number;
  points: Point[];
  sample: Sample;
};
export type Notice =
  | { kind: "progress" | "diverged"; tick: Tick }
  | { kind: "complete"; tick: Tick; score: number }
  | { kind: "preview"; sample: Sample; id: number }
  | { kind: "text"; sample: Sample }
  | { kind: "error" };
