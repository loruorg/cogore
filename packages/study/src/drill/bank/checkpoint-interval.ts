import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const checkpointInterval: Drill = {
  id: "checkpoint-interval",
  title: "Best checkpoint interval",
  track: "cluster",
  lessons: ["goodput-and-failure-math", "distributed-checkpoints"],
  generate(seed) {
    const random = seeded(seed);
    const save = random.pick([0.5, 1, 2, 3, 5, 8]);
    const between = random.pick([3, 4, 6, 8, 12, 24]);
    const answer = Math.sqrt(2 * save * between * 60);
    return {
      prompt:
        "A save stops the run. Failures come at random. Which time between saves loses the least work?",
      given: [
        given("Time of one save", save, "min"),
        given("Mean time between failures", between, "h"),
      ],
      answer,
      unit: "min",
      tolerance: 0.1,
      steps: [
        `Mean time between failures: ${between} × 60 = ${amount(between * 60, "min")}.`,
        "The loss is save / interval + interval / (2 × MTBF). It is smallest at the square root of 2 × save × MTBF.",
        `√(2 × ${save} × ${num(between * 60)}) = √${num(2 * save * between * 60)} = ${amount(answer, "min")}.`,
      ],
      anchor:
        "The interval grows with the square root: a save that is 4 times faster lets you save twice as often.",
    };
  },
};
