import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const decodeLimit: Drill = {
  id: "decode-limit",
  title: "Decode speed from bandwidth",
  track: "inference",
  lessons: ["prefill-and-decode", "roofline-model"],
  generate(seed) {
    const random = seeded(seed);
    const parameters = random.pick([8e9, 13e9, 34e9, 70e9, 120e9]);
    const bits = random.pick([4, 8, 16]);
    const gpus = random.pick([1, 2, 4, 8]);
    const bandwidth = random.pick([2, 3.3, 4.8, 8]);
    const share = random.pick([50, 60, 70, 80]);
    const weights = (parameters * bits) / 8;
    const real = gpus * bandwidth * 1e12 * (share / 100);
    const answer = real / weights;
    return {
      prompt:
        "One sequence decodes alone. Each new token reads all weights once, and the KV cache is small. Tensor parallelism adds the bandwidth of the GPUs. What is the upper limit of the decode speed?",
      given: [
        given("Parameters", parameters),
        given("Bits per weight", bits),
        given("GPUs", gpus),
        given("Memory bandwidth per GPU", bandwidth, "TB/s"),
        given("Bandwidth you reach", share, "%"),
      ],
      answer,
      unit: "tokens/s",
      tolerance: 0.1,
      steps: [
        `Weights: ${num(parameters)} × ${bits / 8} bytes = ${amount(weights / 1e9, "GB")}.`,
        `Real bandwidth: ${gpus} × ${bandwidth} × ${share / 100} = ${amount(real / 1e12, "TB/s")}.`,
        `${num(real / 1e9)} GB/s / ${num(weights / 1e9)} GB = ${amount(answer, "tokens/s")}.`,
      ],
      anchor:
        "Bandwidth over weight bytes. FLOPs do not enter: a batch of one leaves the compute units idle.",
    };
  },
};
