import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const storageReadRate: Drill = {
  id: "storage-read-rate",
  title: "Read rate of the training data",
  track: "cluster",
  lessons: ["training-storage", "deterministic-data-loading"],
  generate(seed) {
    const random = seeded(seed);
    const gpus = random.pick([512, 1024, 4096, 8192, 16_384]);
    const each = random.pick([1000, 2000, 5000, 8000, 10_000]);
    const bytes = random.pick([2, 4]);
    const factor = random.pick([1, 1.5, 2, 4]);
    const reads =
      factor === 1
        ? "Each batch reads exactly the bytes it uses."
        : "Shuffled reads fetch more than the batch uses.";
    const tokens = gpus * each;
    const answer = (tokens * bytes * factor) / 1e6;
    return {
      prompt: `The corpus is stored as tokens. ${reads} What read rate does the whole job need?`,
      given: [
        given("GPUs", gpus),
        given("Speed per GPU", each, "tokens/s"),
        given("Bytes per token", bytes),
        given("Bytes read per byte used", factor),
      ],
      answer,
      unit: "MB/s",
      tolerance: 0.1,
      steps: [
        `The job uses ${num(gpus)} × ${num(each)} = ${amount(tokens, "tokens/s")}.`,
        `Bytes: ${num(tokens)} × ${bytes} × ${factor} = ${amount(answer, "MB/s")}.`,
      ],
      anchor:
        "Ten million tokens per second at 4 bytes are only 40 MB/s. Text rarely limits the storage: checkpoints, small files and images do.",
    };
  },
};
