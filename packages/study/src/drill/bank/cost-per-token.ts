import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const costPerToken: Drill = {
  id: "cost-per-token",
  title: "Cost per million tokens",
  track: "inference",
  lessons: ["cost-per-token"],
  generate(seed) {
    const random = seeded(seed);
    const gpus = random.pick([1, 2, 4, 8]);
    const price = random.pick([1.8, 2, 2.5, 3, 4]);
    const each = random.pick([300, 500, 800, 1500, 2500]);
    const use = random.pick([30, 40, 50, 60, 80]);
    const speed = gpus * each;
    const hourly = speed * 3600 * (use / 100);
    const answer = (gpus * price * 1e6) / hourly;
    return {
      prompt:
        "A replica makes output tokens at this speed under full load. Traffic uses only a part of it. What do one million output tokens cost?",
      given: [
        given("GPUs", gpus),
        given("Price of a GPU hour", price, "USD"),
        given("Speed of the replica", speed, "tokens/s"),
        given("Utilization", use, "%"),
      ],
      answer,
      unit: "USD",
      tolerance: 0.1,
      steps: [
        `The replica costs ${gpus} × ${price} = USD ${num(gpus * price)} an hour.`,
        `It sells ${num(speed)} × 3,600 × ${use / 100} = ${num(hourly)} tokens an hour.`,
        `${num(gpus * price)} / ${num(hourly / 1e6)} million = ${amount(answer, "USD")} for one million.`,
      ],
      anchor:
        "At full load, 280 tokens per second is one million an hour. Then the hourly price is the price of a million.",
    };
  },
};
