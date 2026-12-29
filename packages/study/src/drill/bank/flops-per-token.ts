import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

const models = [
  { parameters: 3e9, layers: 28, width: 3072 },
  { parameters: 8e9, layers: 32, width: 4096 },
  { parameters: 34e9, layers: 48, width: 6656 },
  { parameters: 70e9, layers: 80, width: 8192 },
];

export const flopsPerToken: Drill = {
  id: "flops-per-token",
  title: "Training FLOPs per token",
  track: "architecture",
  lessons: ["count-parameters-and-flops"],
  generate(seed) {
    const random = seeded(seed);
    const { parameters, layers, width } = random.pick(models);
    const context = random.pick([4096, 8192, 16_384, 32_768, 65_536]);
    const weights = 6 * parameters;
    const attention = 12 * layers * width * context;
    const answer = weights + attention;
    return {
      prompt:
        "How many FLOPs does one training token cost, forward and backward? Count the weights and the full attention matrix, with no saving from the causal mask.",
      given: [
        given("Parameters", parameters),
        given("Layers", layers),
        given("Width", width),
        given("Context", context, "tokens"),
      ],
      answer,
      unit: "FLOP",
      tolerance: 0.1,
      steps: [
        `Weights: 2 FLOPs forward and 4 backward for each parameter, 6 × ${num(parameters)} = ${num(weights)}.`,
        `Attention: scores and mix cost 4 × layers × width × context forward, and twice that backward. 12 × ${layers} × ${num(width)} × ${num(context)} = ${num(attention)}.`,
        `Total: ${amount(answer, "FLOP")}. Attention is ${num((100 * attention) / answer, 2)}% of it.`,
      ],
      anchor:
        "Start from 6 times the parameters. Add the attention term only when 2 × layers × width × context is not small next to the parameter count.",
    };
  },
};
