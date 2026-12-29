import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const startingLoss: Drill = {
  id: "starting-loss",
  title: "Loss at the first step",
  track: "pretraining",
  lessons: ["next-token-loss", "debug-a-network"],
  generate(seed) {
    const random = seeded(seed);
    const vocabulary = random.pick([
      256, 1000, 8000, 16_000, 32_000, 50_000, 65_536, 100_000, 128_000, 150_000, 200_000, 256_000,
    ]);
    const answer = Math.log(vocabulary);
    const power = Math.floor(Math.log10(vocabulary));
    const front = vocabulary / 10 ** power;
    return {
      prompt:
        "A fresh model gives every token about the same probability. Which loss do you expect at step 0?",
      given: [given("Vocabulary", vocabulary, "tokens")],
      answer,
      unit: "nats",
      tolerance: 0.02,
      steps: [
        `Each token has probability 1 / ${num(vocabulary)}, so the loss is ln ${num(vocabulary)}.`,
        `${num(vocabulary)} is ${num(front)} × 10${power === 1 ? "" : `^${power}`}: ${power} × 2.303 + ${num(Math.log(front))}.`,
        `The loss starts at ${amount(answer, "nats")}. A much higher value means the initial scores are too large.`,
      ],
      anchor:
        "Each factor of 10 adds 2.3 and each factor of 2 adds 0.7. So 100,000 gives 11.5 and 200,000 gives 12.2.",
    };
  },
};
