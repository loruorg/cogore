import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

export const bitsPerByte: Drill = {
  id: "bits-per-byte",
  title: "Bits per byte from the loss",
  track: "pretraining",
  lessons: ["next-token-loss", "tokenizer-design"],
  generate(seed) {
    const random = seeded(seed);
    const loss = random.range(1.5, 3.2, 0.1);
    const bytes = random.range(3, 5, 0.25);
    const bits = loss / Math.LN2;
    const answer = bits / bytes;
    return {
      prompt:
        "You compare two models with different tokenizers. How many bits per byte does this one need?",
      given: [given("Loss", loss, "nats per token"), given("Bytes per token", bytes)],
      answer,
      unit: "bits/byte",
      tolerance: 0.05,
      steps: [
        `Nats to bits: ${loss} / 0.693 = ${num(bits)} bits per token.`,
        `Per byte: ${num(bits)} / ${bytes} = ${amount(answer, "bits/byte")}.`,
      ],
      anchor:
        "Divide by 0.7 for bits, then by about 4 for English text. A loss of 2 nats is near 0.7 bits per byte.",
    };
  },
};
