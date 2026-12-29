import { type Drill, given } from "../drill.ts";
import { num } from "../number.ts";
import { seeded } from "../random.ts";

export const groupAdvantage: Drill = {
  id: "group-advantage",
  title: "Advantage inside a group",
  track: "post-training",
  lessons: ["group-relative-policy-optimization"],
  generate(seed) {
    const random = seeded(seed);
    const size = random.pick([8, 16]);
    const passed = random.range(1, size - 1);
    const reward = random.pick([0, 1]);
    const mean = passed / size;
    const spread = Math.sqrt(mean * (1 - mean));
    const answer = (reward - mean) / spread;
    return {
      prompt: `One prompt gets a group of samples. A pass earns 1 and a fail earns 0. Subtract the group mean and divide by the group standard deviation. What is the advantage of a sample that ${reward ? "passed" : "failed"}?`,
      given: [
        given("Samples", size),
        given("Samples that passed", passed),
        given("Reward of this sample", reward),
      ],
      answer,
      unit: "",
      tolerance: 0.05,
      steps: [
        `Mean: ${passed} / ${size} = ${num(mean)}.`,
        `Standard deviation: √(${num(mean)} × ${num(1 - mean)}) = ${num(spread)}.`,
        `Advantage: (${reward} - ${num(mean)}) / ${num(spread)} = ${num(answer)}.`,
      ],
      anchor:
        "For a pass it is the square root of fails over passes. For a fail turn the fraction over and add a minus sign.",
    };
  },
};
