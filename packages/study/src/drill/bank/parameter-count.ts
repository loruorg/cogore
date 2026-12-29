import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

const shapes = [
  { width: 2048, layers: 24, hidden: 5632 },
  { width: 4096, layers: 32, hidden: 14_336 },
  { width: 5120, layers: 40, hidden: 13_824 },
  { width: 6144, layers: 60, hidden: 16_384 },
  { width: 8192, layers: 80, hidden: 28_672 },
];
const headWidth = 128;

export const parameterCount: Drill = {
  id: "parameter-count",
  title: "Count the parameters",
  track: "architecture",
  lessons: ["count-parameters-and-flops", "feed-forward-and-gating"],
  generate(seed) {
    const random = seeded(seed);
    const { width, layers, hidden } = random.pick(shapes);
    const queryHeads = width / headWidth;
    const pairs = random.pick([4, 8, 16].filter((count) => queryHeads % count === 0));
    const vocabulary = random.pick([32_000, 64_000, 100_000, 128_000]);
    const attention = 2 * width ** 2 + 2 * width * pairs * headWidth;
    const feedForward = 3 * width * hidden;
    const blocks = layers * (attention + feedForward);
    const tables = 2 * vocabulary * width;
    const answer = blocks + tables;
    return {
      prompt:
        "A decoder has no bias terms, a SwiGLU feed-forward block with three matrices, and separate input and output embeddings. The attention heads together span the full width. How many parameters does it have?",
      given: [
        given("Width", width),
        given("Layers", layers),
        given("Feed-forward width", hidden),
        given("Key and value heads", pairs),
        given("Head width", headWidth),
        given("Vocabulary", vocabulary, "tokens"),
      ],
      answer,
      unit: "parameters",
      tolerance: 0.05,
      steps: [
        `Attention: query and output are 2 × ${num(width)}² = ${num(2 * width ** 2)}. Key and value are 2 × ${num(width)} × ${pairs} × ${headWidth} = ${num(2 * width * pairs * headWidth)}.`,
        `Feed-forward: 3 × ${num(width)} × ${num(hidden)} = ${num(feedForward)}.`,
        `All blocks: ${layers} × ${num(attention + feedForward)} = ${num(blocks)}.`,
        `Embeddings: 2 × ${num(vocabulary)} × ${num(width)} = ${num(tables)}.`,
        `Total: ${amount(answer, "parameters")}.`,
      ],
      anchor:
        "Square the width once. With a feed-forward width near 3 times the model width, a block holds about 12 squares, and the embeddings are a small rest.",
    };
  },
};
