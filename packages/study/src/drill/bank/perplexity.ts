import { type Drill, given } from "../drill.ts";
import { num } from "../number.ts";
import { seeded } from "../random.ts";

export const perplexity: Drill = {
  id: "perplexity",
  title: "Perplexity from the loss",
  track: "pretraining",
  lessons: ["next-token-loss", "logs-and-exponents"],
  generate(seed) {
    const random = seeded(seed);
    const loss = random.range(1.4, 4.6, 0.1);
    const answer = Math.exp(loss);
    const whole = Math.floor(loss);
    const rest = Number((loss - whole).toFixed(1));
    return {
      prompt: "A model reports this mean loss in nats per token. What is its perplexity?",
      given: [given("Loss", loss, "nats")],
      answer,
      unit: "",
      tolerance: 0.1,
      steps: [
        `Perplexity is e to the loss: e^${loss}.`,
        ...(rest
          ? [`Split it: e^${whole} × e^${rest} = ${num(Math.exp(whole))} × ${num(Math.exp(rest))}.`]
          : []),
        `The perplexity is ${num(answer)}. This is the effective number of equally likely choices.`,
      ],
      anchor:
        "Know three values: e^0.7 is 2, e^1 is 2.7 and e^2.3 is 10. Add exponents to build the rest.",
    };
  },
};
