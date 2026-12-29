import { type Drill, drawUntil, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const trainingDays: Drill = {
  id: "training-days",
  title: "Days to train",
  track: "pretraining",
  lessons: ["run-planning", "profiling-a-training-step"],
  generate(seed) {
    return drawUntil(
      seeded(seed),
      (random) => {
        const parameters = random.pick([8e9, 13e9, 34e9, 70e9, 120e9]);
        const tokens = random.pick([2e12, 5e12, 10e12, 15e12, 20e12]);
        const gpus = random.pick([1024, 2048, 4096, 8192, 16_384]);
        const peak = random.pick([1000, 2500]);
        const share = random.range(30, 50, 5);
        const work = 6 * parameters * tokens;
        const rate = gpus * peak * 1e12 * (share / 100);
        const answer = work / rate / 86_400;
        return {
          prompt:
            "A dense model trains without interruption. Use 6 FLOPs per parameter and token. How many days does the run take?",
          given: [
            given("Parameters", parameters),
            given("Training tokens", tokens),
            given("GPUs", gpus),
            given("Peak per GPU", peak, "TFLOP/s"),
            given("MFU", share, "%"),
          ],
          answer,
          unit: "days",
          tolerance: 0.1,
          steps: [
            `Work: 6 × ${num(parameters)} × ${num(tokens)} = ${amount(work, "FLOP")}.`,
            `Real speed: ${num(gpus)} × ${num(peak * 1e12)} × ${share / 100} = ${amount(rate, "FLOP/s")}.`,
            `Time: ${amount(work / rate, "s")}.`,
            `One day has 86,400 s, so the run takes ${amount(answer, "days")}.`,
          ],
          anchor:
            "A day is about 10⁵ s. A GPU with 1 PFLOP/s at 40% gives about 3.5 × 10¹⁹ FLOPs in a day.",
        };
      },
      2,
      200,
    );
  },
};
