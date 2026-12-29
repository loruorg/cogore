import { type Drill, drawUntil, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

const models = [
  { parameters: 8e9, token: 130 },
  { parameters: 34e9, token: 200 },
  { parameters: 70e9, token: 330 },
];

export const batchThatFits: Drill = {
  id: "batch-that-fits",
  title: "Sequences that fit in memory",
  track: "inference",
  lessons: ["kv-cache-memory", "continuous-batching"],
  generate(seed) {
    return drawUntil(
      seeded(seed),
      (random) => {
        const { parameters, token } = random.pick(models);
        const gpus = random.pick([1, 2, 4, 8]);
        const memory = random.pick([80, 140, 190]);
        const context = random.pick([2000, 4000, 8000, 16_000, 32_000]);
        const weights = (parameters * 2) / 1e9;
        const usable = gpus * memory * 0.9;
        const sequence = (token * context) / 1e6;
        const answer = Math.max(0, Math.floor((usable - weights) / sequence));
        return {
          prompt:
            "A replica holds 16-bit weights and keeps 10% of its memory free. How many sequences of this length fit at the same time?",
          given: [
            given("Parameters", parameters),
            given("GPUs", gpus),
            given("Memory per GPU", memory, "GB"),
            given("KV cache per token", token, "KB"),
            given("Sequence", context, "tokens"),
          ],
          answer,
          unit: "sequences",
          tolerance: 0.1,
          steps: [
            `Usable memory: ${gpus} × ${memory} GB × 0.9 = ${amount(usable, "GB")}.`,
            `Weights: ${num(parameters)} × 2 bytes = ${amount(weights, "GB")}. That leaves ${amount(usable - weights, "GB")} for the cache.`,
            `One sequence: ${token} KB × ${num(context)} = ${amount(sequence, "GB")}.`,
            `${num(usable - weights)} / ${num(sequence)}, rounded down, is ${amount(answer, "sequences")}.`,
          ],
          anchor:
            "One billion parameters in 16-bit take 2 GB. Take the weights off first: they decide if any batch fits at all.",
        };
      },
      4,
      2000,
    );
  },
};
