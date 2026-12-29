import { type BankKind, bankQuestion } from "./bank.ts";
import { data } from "./data.ts";
import { infrastructure } from "./infrastructure.ts";
import type { Question } from "./question.ts";
import { serving } from "./serving.ts";

export { shiftDay } from "../game/day.ts";

const extra = { ...data, ...infrastructure, ...serving };
type Kind = BankKind | keyof typeof extra;
type PickOfDay = readonly [kind: Kind, seed: number];

export const firstDay = "2026-12-29";
const dayMs = 86_400_000;
const start = Date.parse(firstDay);

export const calendar: readonly PickOfDay[] = [
  ["chat-cache", 9],
  ["queue-drain", 2],
  ["quantized-size", 6],
  ["crawl-yield", 4],
  ["electricity-bill", 1],
  ["pipeline-bubble", 3],
  ["checkpoint-copy", 5],
  ["context-budget", 1],
  ["run-cost", 4],
  ["image-patches", 2],
  ["batch-that-fits", 7],
  ["cache-misses", 6],
  ["epochs-per-source", 3],
  ["all-reduce-time", 2],
  ["answer-time", 1],

  ["vector-table", 4],
  ["training-days", 2],
  ["power-budget", 7],
  ["score-interval", 5],
  ["prefix-savings", 4],
  ["cluster-mtbf", 1],
  ["in-flight", 5],
  ["compute-optimal-size", 4],
  ["checkpoint-retention", 6],
  ["decode-limit", 3],
  ["duplicate-pairs", 8],
  ["rollout-workers", 2],
  ["bits-per-byte", 4],
  ["agent-bill", 9],
  ["storage-read-rate", 6],

  ["kv-cache-size", 7],
  ["index-probes", 2],
  ["cluster-power", 1],
  ["packed-batches", 5],
  ["prefill-time", 4],
  ["uplink-ratio", 1],
  ["run-goodput", 3],
  ["replica-count", 2],
  ["flops-per-token", 1],
  ["log-retention", 5],
  ["gradient-noise-scale", 4],
  ["cost-per-token", 2],
  ["checkpoint-interval", 10],
  ["sharding-memory", 5],
  ["tokens-per-gpu-second", 3],

  ["answer-time", 8],
  ["run-cost", 2],
  ["prefix-savings", 2],
  ["all-reduce-time", 7],
  ["cache-misses", 2],
  ["image-patches", 9],
  ["pipeline-bubble", 1],
  ["chat-cache", 4],
  ["electricity-bill", 5],
  ["batch-that-fits", 1],
  ["crawl-yield", 2],
  ["queue-drain", 1],
  ["quantized-size", 8],
  ["context-budget", 3],
  ["checkpoint-copy", 6],

  ["epochs-per-source", 7],
  ["storage-read-rate", 2],
  ["training-days", 6],
  ["duplicate-pairs", 1],
  ["agent-bill", 4],
  ["in-flight", 1],
  ["decode-limit", 4],
  ["vector-table", 2],
  ["score-interval", 9],
  ["power-budget", 1],
  ["compute-optimal-size", 7],
  ["cluster-mtbf", 4],
  ["checkpoint-retention", 1],
  ["bits-per-byte", 6],
  ["rollout-workers", 3],

  ["uplink-ratio", 10],
  ["cost-per-token", 4],
  ["index-probes", 7],
  ["kv-cache-size", 2],
  ["run-goodput", 1],
  ["replica-count", 5],
  ["cluster-power", 2],
  ["sharding-memory", 3],
  ["log-retention", 1],
  ["tokens-per-gpu-second", 5],
  ["checkpoint-interval", 4],
  ["prefill-time", 1],
  ["packed-batches", 9],
  ["flops-per-token", 2],
  ["gradient-noise-scale", 3],
];

export const utcDay = (time: number) => new Date(time).toISOString().slice(0, 10);

function validDay(day: string) {
  return (
    /^[1-9]\d{3}-\d\d-\d\d$/u.test(day) &&
    Number.isFinite(Date.parse(day)) &&
    utcDay(Date.parse(day)) === day
  );
}

export function playDay(requested: string | null, today: string) {
  return requested && validDay(requested) && requested < today ? requested : today;
}

function isExtra(kind: Kind): kind is keyof typeof extra {
  return Object.hasOwn(extra, kind);
}

/** Earlier practice days and later cycles keep the spacing and draw fresh inputs. */
export function questionOfDay(day: string): Question & { kind: Kind; seed: number } {
  if (!validDay(day)) throw new RangeError("Use a calendar date in YYYY-MM-DD format.");
  const index = (Date.parse(day) - start) / dayMs;
  const cycle = Math.floor(index / calendar.length);
  const choice = calendar[index - cycle * calendar.length];
  if (!choice) throw new Error("Check the estimate calendar for a missing day.");
  const [kind, base] = choice;
  const seed = base + cycle * 1009;
  const question = isExtra(kind) ? extra[kind](seed) : bankQuestion(kind, seed);
  return { kind, seed, ...question };
}

/** Practice uses the same model. Skip draws that would let the learner repeat the last answer. */
export function nextEstimate(current: ReturnType<typeof questionOfDay>) {
  const { kind } = current;
  for (let offset = 1; offset <= 128; offset++) {
    const seed = current.seed + offset;
    const question = isExtra(kind) ? extra[kind](seed) : bankQuestion(kind, seed);
    if (question.answer !== current.answer) return { kind, seed, ...question };
  }
  return undefined;
}
