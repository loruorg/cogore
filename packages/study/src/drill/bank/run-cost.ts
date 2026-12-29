import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const runCost: Drill = {
  id: "run-cost",
  title: "Cost of a training run",
  track: "cluster",
  lessons: ["capacity-and-cost", "run-planning"],
  generate(seed) {
    const random = seeded(seed);
    const gpus = random.pick([256, 512, 1024, 2048, 4096, 8192, 16_384]);
    const days = random.pick([7, 14, 21, 30, 45, 60, 90]);
    const price = random.pick([1.8, 2, 2.5, 3, 3.5]);
    const goodput = random.pick([80, 85, 90, 95]);
    const hours = (gpus * days * 24) / (goodput / 100);
    const answer = hours * price;
    return {
      prompt:
        "A run needs this many days of pure progress. Goodput stretches the wall time, and you pay for all of it. What does the run cost?",
      given: [
        given("GPUs", gpus),
        given("Days of progress", days),
        given("Goodput", goodput, "%"),
        given("Price of a GPU hour", price, "USD"),
      ],
      answer,
      unit: "USD",
      tolerance: 0.1,
      steps: [
        `Wall time: ${days} / ${goodput / 100} = ${amount(days / (goodput / 100), "days")}.`,
        `GPU hours: ${num(gpus)} × ${num(days / (goodput / 100))} × 24 = ${num(hours)}.`,
        `Cost: ${num(hours)} × ${price} = ${amount(answer, "USD")}.`,
      ],
      anchor:
        "At USD 2 an hour, 1,000 GPUs cost about USD 50,000 a day, or USD 1.5 million a month.",
    };
  },
};
