import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const prefillTime: Drill = {
  id: "prefill-time",
  title: "Time to read a prompt",
  track: "inference",
  lessons: ["prefill-and-decode", "chunked-prefill"],
  generate(seed) {
    const random = seeded(seed);
    const parameters = random.pick([8e9, 34e9, 70e9, 120e9]);
    const prompt = random.pick([1000, 2000, 8000, 32_000, 100_000]);
    const gpus = random.pick([1, 2, 4, 8]);
    const peak = random.pick([1000, 2500]);
    const share = random.pick([40, 50, 60, 70]);
    const work = 2 * parameters * prompt;
    const rate = gpus * peak * 1e12 * (share / 100);
    const answer = (work / rate) * 1000;
    return {
      prompt:
        "A replica reads one prompt with no cached prefix. Count 2 FLOPs per parameter and token. How long is the prefill?",
      given: [
        given("Parameters", parameters),
        given("Prompt", prompt, "tokens"),
        given("GPUs", gpus),
        given("Peak per GPU", peak, "TFLOP/s"),
        given("Share of peak", share, "%"),
      ],
      answer,
      unit: "ms",
      tolerance: 0.1,
      steps: [
        `Work: 2 × ${num(parameters)} × ${num(prompt)} = ${amount(work, "FLOP")}.`,
        `Real speed: ${gpus} × ${num(peak * 1e12)} × ${share / 100} = ${amount(rate, "FLOP/s")}.`,
        `${num(work)} / ${num(rate)} = ${num(work / rate)} s, or ${amount(answer, "ms")}.`,
      ],
      anchor:
        "At 0.5 PFLOP/s of real speed, a 70 billion parameter model reads about 3,600 tokens per second on each GPU.",
    };
  },
};
