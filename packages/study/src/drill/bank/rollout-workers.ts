import { type Drill, drawUntil, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const rolloutWorkers: Drill = {
  id: "rollout-workers",
  title: "Rollout workers for one trainer",
  track: "post-training",
  lessons: ["rl-training-systems", "inference-for-rl"],
  generate(seed) {
    return drawUntil(
      seeded(seed),
      (random) => {
        const samples = random.pick([256, 512, 1024, 2048, 4096]);
        const length = random.pick([1000, 2000, 4000, 8000, 16_000]);
        const step = random.pick([20, 30, 60, 90, 120]);
        const speed = random.pick([2000, 4000, 5000, 8000, 10_000]);
        const need = samples * length;
        const rate = need / step;
        const answer = Math.ceil(rate / speed);
        return {
          prompt:
            "The trainer must never wait. How many rollout workers make enough tokens for each training step?",
          given: [
            given("Samples per training step", samples),
            given("Mean length of a sample", length, "tokens"),
            given("Time of a training step", step, "s"),
            given("Speed of one worker", speed, "tokens/s"),
          ],
          answer,
          unit: "workers",
          tolerance: 0.1,
          steps: [
            `One step uses ${num(samples)} × ${num(length)} = ${num(need)} tokens.`,
            `The trainer uses ${num(need)} / ${step} = ${amount(rate, "tokens/s")}.`,
            `${num(rate)} / ${num(speed)} = ${num(rate / speed)}. Round up to ${amount(answer, "workers")}.`,
          ],
          anchor:
            "Compare two rates in tokens per second. The mean hides the tail: with long samples, add a margin or let steps mix samples of different age.",
        };
      },
      5,
      1000,
    );
  },
};
