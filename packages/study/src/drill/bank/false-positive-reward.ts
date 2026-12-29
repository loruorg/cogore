import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const falsePositiveReward: Drill = {
  id: "false-positive-reward",
  title: "Reward from a grader that errs",
  track: "environments",
  lessons: ["write-a-grader", "verifiable-rewards", "reward-hacking"],
  generate(seed) {
    const random = seeded(seed);
    const solved = random.pick([1, 2, 5, 10, 20, 30, 50]);
    const wrong = random.pick([1, 2, 3, 5, 10]);
    const missed = random.pick([0, 5, 10, 20]);
    const real = (solved / 100) * (1 - missed / 100);
    const false_ = (1 - solved / 100) * (wrong / 100);
    const answer = real + false_;
    return {
      prompt:
        "The grader pays 1 when it accepts a sample. It accepts some wrong samples and rejects some right ones. What mean reward does the run report?",
      given: [
        given("Samples that are right", solved, "%"),
        given("Wrong samples it accepts", wrong, "%"),
        given("Right samples it rejects", missed, "%"),
      ],
      answer,
      unit: "",
      tolerance: 0.05,
      steps: [
        `Right and accepted: ${solved / 100} × ${num(1 - missed / 100)} = ${num(real)}.`,
        `Wrong and accepted: ${num(1 - solved / 100)} × ${wrong / 100} = ${num(false_)}.`,
        `Mean reward: ${num(answer)}. Of this reward, ${amount((100 * false_) / answer, "%", 2)} pays for wrong samples.`,
      ],
      anchor:
        "Compare the pass rate with the error rate. When both are near 5%, about half of the reward teaches the wrong thing.",
    };
  },
};
