import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const pipelineBubble: Drill = {
  id: "pipeline-bubble",
  title: "Idle share of a pipeline",
  track: "distributed",
  lessons: ["pipeline-parallelism"],
  generate(seed) {
    const random = seeded(seed);
    const stages = random.pick([4, 8, 12, 16, 32]);
    const parts = random.pick([4, 8, 16, 32, 64, 128]);
    const slots = parts + stages - 1;
    const answer = (100 * (stages - 1)) / slots;
    return {
      prompt:
        "A pipeline has balanced stages and one flush per step. What share of the time does each stage sit idle?",
      given: [given("Stages", stages), given("Micro-batches per step", parts)],
      answer,
      unit: "%",
      tolerance: 0.05,
      steps: [
        `A step takes ${parts} + ${stages} - 1 = ${slots} slots. Each stage works in ${parts} of them.`,
        `Idle share: ${stages - 1} / ${slots} = ${num((stages - 1) / slots)}, or ${amount(answer, "%")}.`,
      ],
      anchor:
        "With 4 times as many micro-batches as stages the bubble is near 20%. With 10 times as many it is near 9%.",
    };
  },
};
