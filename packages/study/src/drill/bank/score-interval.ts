import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const scoreInterval: Drill = {
  id: "score-interval",
  title: "Error bar of a benchmark score",
  track: "evaluation",
  lessons: ["sample-size-and-power", "variance-and-intervals"],
  generate(seed) {
    const random = seeded(seed);
    const score = random.range(20, 90, 5);
    const items = random.pick([100, 164, 200, 400, 500, 1000, 2000, 5000]);
    const share = score / 100;
    const error = Math.sqrt((share * (1 - share)) / items);
    const answer = 196 * error;
    return {
      prompt:
        "A model passes this share of independent questions. How many points does the 95% interval reach on each side of the score?",
      given: [given("Score", score, "%"), given("Questions", items)],
      answer,
      unit: "points",
      tolerance: 0.1,
      steps: [
        `Standard error: √(${share} × ${num(1 - share)} / ${num(items)}) = ${num(error)}.`,
        `Times 1.96: ${num(1.96 * error)}, or ${amount(answer, "points")} on each side.`,
      ],
      anchor:
        "Near 50% the reach is about 100 / √n points: 10 points for 100 questions, 3 for 1,000.",
    };
  },
};
