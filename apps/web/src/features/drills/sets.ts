import { type Drill, drillById, drills } from "@cogore/study/drill";

/** The subjects of the setup screen. Every drill is in exactly one (sets.test.ts). */
export const subjects = {
  model: [
    "parameter-count",
    "flops-per-token",
    "starting-loss",
    "perplexity",
    "bits-per-byte",
    "epochs-per-source",
    "band-match-probability",
  ],
  run: [
    "compute-optimal-size",
    "training-days",
    "tokens-per-gpu-second",
    "gradient-noise-scale",
    "run-cost",
    "cluster-power",
    "storage-read-rate",
  ],
  parallel: [
    "sharding-memory",
    "all-reduce-time",
    "pipeline-bubble",
    "cluster-mtbf",
    "checkpoint-interval",
    "run-goodput",
  ],
  serving: [
    "kv-cache-size",
    "batch-that-fits",
    "prefill-time",
    "decode-limit",
    "speculative-speedup",
    "quantized-size",
    "cost-per-token",
  ],
  learning: [
    "score-interval",
    "questions-for-a-gap",
    "advantage-by-hand",
    "clipped-objective",
    "group-advantage",
    "rollout-workers",
    "false-positive-reward",
  ],
} as const satisfies Record<string, readonly string[]>;
export type Subject = keyof typeof subjects;
export const subjectIds = Object.keys(subjects) as Subject[];

export const setIds = ["weak", "mixed", ...subjectIds] as const;
export type SetId = (typeof setIds)[number];
export const isSet = (value: string | null): value is SetId =>
  (setIds as readonly (string | null)[]).includes(value);

export const drillsOf = (subject: Subject): Drill[] =>
  subjects[subject].map((id) => {
    const drill = drillById(id);
    if (!drill) throw new Error(`Unknown drill: ${id}`);
    return drill;
  });

export interface Question {
  drill: Drill;
  seed: number;
}
const newSeed = () => Math.floor(Math.random() * 2 ** 31);
export const ask = (drill: Drill): Question => ({ drill, seed: newSeed() });

function shuffled<T>(items: readonly T[]): T[] {
  const out = [...items];
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [out[i], out[j]] = [out[j] as T, out[i] as T];
  }
  return out;
}
/** `count` questions. The drills repeat only when the set is shorter than the round. */
export function questionsOf(pool: readonly Drill[], count: number): Question[] {
  const out: Question[] = [];
  while (pool.length && out.length < count) out.push(...shuffled(pool).map(ask));
  return out.slice(0, count);
}
/** `weakest` holds every drill ID, the weakest first. */
export function round(set: SetId, count: number, weakest: readonly string[]): Question[] {
  if (set === "mixed") return questionsOf(drills, count);
  if (set !== "weak") return questionsOf(drillsOf(set), count);
  const pool = weakest.slice(0, count).flatMap((id) => drillById(id) ?? []);
  return questionsOf(pool, count);
}
