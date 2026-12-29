import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const quantizedSize: Drill = {
  id: "quantized-size",
  title: "Size of quantized weights",
  track: "inference",
  lessons: ["quantized-inference", "low-precision-formats"],
  generate(seed) {
    const random = seeded(seed);
    const parameters = random.pick([3e9, 8e9, 13e9, 34e9, 70e9, 120e9, 400e9]);
    const bits = random.pick([3, 4, 5, 6, 8]);
    const group = random.pick([32, 64, 128]);
    const scale = random.pick([16, 32]);
    const each = bits + scale / group;
    const answer = (parameters * each) / 8 / 1e9;
    return {
      prompt:
        "Each group of weights shares one stored scale. Every weight is quantized. How large are the weights?",
      given: [
        given("Parameters", parameters),
        given("Bits per weight", bits),
        given("Weights per group", group),
        given("Bits per scale", scale),
      ],
      answer,
      unit: "GB",
      tolerance: 0.05,
      steps: [
        `The scale adds ${scale} / ${group} = ${num(scale / group)} bits to each weight. Together ${num(each)} bits.`,
        `${num(parameters)} × ${num(each)} / 8 = ${amount(answer, "GB")}.`,
      ],
      anchor:
        "At 4 bits the size in GB is half the parameters in billions. Small groups add up to a bit for each weight, so ask for the group size.",
    };
  },
};
