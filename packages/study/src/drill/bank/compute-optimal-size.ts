import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const computeOptimalSize: Drill = {
  id: "compute-optimal-size",
  title: "Model size for a compute budget",
  track: "pretraining",
  lessons: ["compute-optimal-training", "scaling-laws"],
  generate(seed) {
    const random = seeded(seed);
    // Exponentiation can round differently across runtimes. The published draw must match exactly.
    const compute = random.pick([1, 2, 3, 5, 8]) * random.pick([1e22, 1e23, 1e24, 1e25]);
    const ratio = random.pick([20, 40, 100, 200]);
    const square = compute / (6 * ratio);
    const answer = Math.sqrt(square);
    return {
      prompt:
        "You spend the whole budget on one dense run with a fixed number of tokens per parameter. Training costs 6 FLOPs per parameter and token. How many parameters does the model get?",
      given: [given("Compute", compute, "FLOP"), given("Tokens per parameter", ratio)],
      answer,
      unit: "parameters",
      tolerance: 0.1,
      steps: [
        `Tokens are ${ratio} × N, so the compute is 6 × N × ${ratio} × N = ${num(6 * ratio)} × N².`,
        `N² = ${num(compute)} / ${num(6 * ratio)} = ${num(square)}.`,
        `N = ${amount(answer, "parameters")}, trained on ${num(answer * ratio)} tokens.`,
      ],
      anchor:
        "At 20 tokens per parameter, 10²⁴ FLOPs give about 90 billion parameters. 100 times the compute gives 10 times the size.",
    };
  },
};
