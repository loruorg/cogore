import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const gradientNoiseScale: Drill = {
  id: "gradient-noise-scale",
  title: "Batch where noise equals signal",
  track: "pretraining",
  lessons: ["batch-size-and-noise"],
  generate(seed) {
    const random = seeded(seed);
    const signal = random.pick([0.05, 0.1, 0.2, 0.25, 0.5]);
    const spread = random.pick([2, 4, 5, 8, 10]);
    const ratio = spread / signal;
    const answer = ratio ** 2;
    return {
      prompt:
        "The gradient of one sequence differs from the true gradient by this root mean square distance. At which batch size is the noise of the mean gradient as large as the true gradient?",
      given: [
        given("Norm of the true gradient", signal),
        given("Distance of one sequence", spread),
      ],
      answer,
      unit: "sequences",
      tolerance: 0.1,
      steps: [
        `The noise of a mean over B sequences is ${spread} / √B.`,
        `Set it equal to ${signal}: √B = ${spread} / ${signal} = ${num(ratio)}.`,
        `B = ${num(ratio)}² = ${amount(answer, "sequences")}.`,
      ],
      anchor:
        "Square the ratio of noise to signal. Far below that batch, a double batch almost halves the steps. Far above it, more data per step is wasted.",
    };
  },
};
