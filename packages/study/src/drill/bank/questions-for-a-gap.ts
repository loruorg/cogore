import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const questionsForAGap: Drill = {
  id: "questions-for-a-gap",
  title: "Questions to see a gap",
  track: "evaluation",
  lessons: ["sample-size-and-power", "online-experiments"],
  generate(seed) {
    const random = seeded(seed);
    const score = random.range(20, 80, 10);
    const gap = random.pick([1, 2, 3, 4, 5, 10]);
    const share = score / 100;
    const spread = share * (1 - share);
    const answer = (16 * spread) / (gap / 100) ** 2;
    return {
      prompt:
        "Two models answer separate question sets. You want 80% power at the 5% level. How many questions does each model need to show this gap?",
      given: [given("Score near", score, "%"), given("Gap", gap, "points")],
      answer,
      unit: "questions",
      tolerance: 0.1,
      steps: [
        `Variance of one question: ${share} × ${num(1 - share)} = ${num(spread)}.`,
        `The rule for 80% power and 5% is 16 × variance / gap². The 16 is 2 × (1.96 + 0.84)², rounded.`,
        `16 × ${num(spread)} / ${gap / 100}² = ${amount(answer, "questions")} for each model.`,
      ],
      anchor:
        "Near 50% it is 4 / gap². A gap of 2 points needs 10,000 questions, and half the gap needs 4 times as many.",
    };
  },
};
