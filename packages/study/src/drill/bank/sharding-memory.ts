import { type Drill, given } from "../drill.ts";
import { amount, num } from "../number.ts";
import { seeded } from "../random.ts";

const stages = [
  { whole: 16, shared: 0, text: "Stage 0 shards nothing" },
  { whole: 4, shared: 12, text: "Stage 1 shards the 12 bytes of optimizer state" },
  { whole: 2, shared: 14, text: "Stage 2 shards optimizer state and gradients, 14 bytes" },
  { whole: 0, shared: 16, text: "Stage 3 shards all 16 bytes" },
] as const;

export const shardingMemory: Drill = {
  id: "sharding-memory",
  title: "Memory per GPU when state is sharded",
  track: "distributed",
  lessons: ["sharded-optimizers", "memory-budget-of-a-step"],
  generate(seed) {
    const random = seeded(seed);
    const parameters = random.pick([2e9, 3e9, 7e9, 8e9, 13e9]);
    const gpus = random.pick([8, 16, 32, 64]);
    const level = random.pick([0, 1, 2, 3] as const);
    const stage = stages[level];
    const answer = (parameters * (stage.whole + stage.shared / gpus)) / 1e9;
    return {
      prompt:
        "Data-parallel training with AdamW shards its state with ZeRO. Weights and gradients are 16-bit. The master weights and both moments are 32-bit. How much memory does this state take on each GPU, without activations?",
      given: [given("Parameters", parameters), given("GPUs", gpus), given("ZeRO stage", level)],
      answer,
      unit: "GB",
      tolerance: 0.05,
      steps: [
        "One parameter: 2 bytes of weight, 2 of gradient, 4 of master weight and 8 of moments. Together 16 bytes.",
        `${stage.text}. Each GPU holds ${stage.whole} + ${stage.shared} / ${gpus} = ${num(stage.whole + stage.shared / gpus)} bytes per parameter.`,
        `${num(parameters)} × ${num(stage.whole + stage.shared / gpus)} bytes = ${amount(answer, "GB")}.`,
      ],
      anchor:
        "Remember 16, 4, 2, 0: the bytes per parameter that stay whole with no sharding and at stages 1, 2 and 3.",
    };
  },
};
