import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const tokensPerGpuSecond: Drill = {
  id: "tokens-per-gpu-second",
  title: "Training tokens per GPU and second",
  track: "pretraining",
  lessons: ["profiling-a-training-step", "count-parameters-and-flops"],
  generate(seed) {
    const random = seeded(seed);
    const parameters = random.pick([1e9, 3e9, 8e9, 13e9, 34e9, 70e9]);
    const peak = random.pick([1000, 2500]);
    const share = random.range(25, 55, 5);
    const real = peak * 1e12 * (share / 100);
    const answer = real / (6 * parameters);
    return {
      prompt:
        "A dense model trains with short context. How many tokens per second does each GPU process?",
      given: [
        given("Parameters", parameters),
        given("Peak per GPU", peak, "TFLOP/s"),
        given("MFU", share, "%"),
      ],
      answer,
      unit: "tokens/s",
      tolerance: 0.1,
      steps: [
        `One token: 6 × ${num(parameters)} = ${amount(6 * parameters, "FLOP")}.`,
        `Real speed: ${num(peak * 1e12)} × ${share / 100} = ${amount(real, "FLOP/s")}.`,
        `Tokens: ${num(real)} / ${num(6 * parameters)} = ${amount(answer, "tokens/s")}.`,
      ],
      anchor:
        "At 1 PFLOP/s and 40% MFU, an 8 billion parameter model gives about 8,000 tokens per second. Scale from there.",
    };
  },
};
