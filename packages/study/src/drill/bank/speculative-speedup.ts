import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const speculativeSpeedup: Drill = {
  id: "speculative-speedup",
  title: "Speedup of speculative decoding",
  track: "inference",
  lessons: ["speculative-decoding"],
  generate(seed) {
    const random = seeded(seed);
    const accept = random.range(0.5, 0.9, 0.05);
    const length = random.range(2, 8);
    const cost = random.pick([0.02, 0.05, 0.1, 0.15]);
    const tokens = (1 - accept ** (length + 1)) / (1 - accept);
    const time = 1 + length * cost;
    const answer = tokens / time;
    return {
      prompt:
        "A draft model proposes tokens one by one, and the large model checks them in one pass. Each draft token is accepted with the same probability until the first miss, and the check always gives one more token. How many times faster is it than plain decoding?",
      given: [
        given("Acceptance probability", accept),
        given("Draft tokens per round", length),
        given("Cost of a draft token, in large passes", cost),
      ],
      answer,
      unit: "times",
      tolerance: 0.05,
      steps: [
        `Tokens per round: (1 - ${accept}^${length + 1}) / (1 - ${accept}) = ${num(tokens)}.`,
        `Time per round: 1 + ${length} × ${cost} = ${num(time)} large passes.`,
        `Speedup: ${num(tokens)} / ${num(time)} = ${amount(answer, "times")}.`,
      ],
      anchor:
        "The tokens per round never pass 1 / (1 - acceptance). At 0.8 that cap is 5, so a longer draft soon only adds cost.",
    };
  },
};
