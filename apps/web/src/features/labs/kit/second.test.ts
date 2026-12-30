import { expect, it } from "vitest";
import { gradient, softmax, start, target } from "../next-token-loss/model";
import { choices, order } from "../run-console/model";
import type { Experiment } from "./state";

const labs = import.meta.glob<{ settings: Experiment<unknown[]> }>("../*/live.ts", { eager: true });
const scores: number[] = [...start];
for (let step = 0; step < 5; step++) {
  scores[target] = -6;
  gradient(softmax(scores)).forEach((pull, i) => {
    scores[i] = (scores[i] ?? 0) - pull;
  });
}
scores[target] = 4;
const solutions: Record<string, unknown[]> = {
  "arena-ratings": [40, 20],
  "attention-microscope": [1, 2, 2],
  "average-precision": [0.6, 0.75],
  "backward-pass": [-1, 2, 3],
  "batch-scheduler": [11, true],
  "bpe-merges": ["abababababababab", [0, 0]],
  "chunk-budget": [512],
  "clip-ratio": [1.3, 0.3],
  "coalesced-access": [2, 2],
  "data-mixture": [61, 76],
  "decode-balance": [[12, 2, 1, 0, 8, 6, 1, 0, 7, 5, 3, 0], -1, 2],
  "denoise-steps": [24, 1.25, 43],
  "difficulty-band": [[0, 1, 1, 1, 1, 1, 1, 2], 8, 21],
  "draft-cutoff": [0, false],
  "duplicate-curve": [4],
  "environment-loop": ["A", ["Inspect", "Refund A", "Close"]],
  "expert-router": [[-0.15, 0.15, 0.15, 0.15], Array(12).fill(null), 1, 0, false],
  "fabric-paths": [11, true],
  "failure-goodput": [11, 16384],
  "feature-directions": [[true, true, false, false, false], 252, 0.5],
  "first-k-of-n": [6, 32],
  "float-bits": ["FP16", 26624],
  "frame-buffer": [80, 1, 1, 1200],
  "graph-search": [264, 125, 10, 4],
  "group-advantage": [[true, true, true, true, true, true, false, false]],
  "kv-pages": [8, 4, true, 4, 4, "a"],
  "kv-sharing": ["GQA", 98304, 2],
  "lamp-timing": [980, "A"],
  "layout-planner": [8, 4],
  "load-latency": [38],
  "loss-spike": ["Overflow", "Reduce scale"],
  "mask-builder": [
    [
      true,
      false,
      false,
      false,
      false,
      true,
      true,
      false,
      false,
      false,
      false,
      false,
      true,
      false,
      false,
      true,
      false,
      true,
      true,
      false,
      false,
      false,
      false,
      false,
      false,
    ],
    15,
  ],
  "next-token-loss": [scores],
  "noise-scale": [5],
  "optimizer-race": [-1.7, 0.72, 0.065],
  "optimizer-shards": [3, 4],
  "overlap-timeline": [3, true],
  "packing-rows": [[3, 0, 2, 1], -1, true],
  "parameter-map": [6144, 8, 65536, 3],
  "pipeline-schedule": [16, "split"],
  "policy-bandit": [72, false],
  "quantize-weights": [9, 100, true],
  "recompute-timeline": [29],
  "reward-loophole": [true, true, 20, 3],
  "ring-all-reduce": [6, 11],
  "rollout-fleet": [10, 950],
  roofline: [156, "attention"],
  "rotary-dial": [138, 12, 4],
  "run-console": [
    46,
    order(46).map((incident, i) => choices(incident, 46, i).findIndex((choice) => choice.fix)),
    63,
  ],
  "run-planner": [6, 4, 60, 2],
  sampler: [[1, 4, 4, 1, 1, 1], 1, 50, 90, false],
  "scaling-explorer": [32],
  "scaling-fit": [[true, true, false, true, false, false]],
  "schedule-designer": [16, 40, 0.05, false],
  "score-interval": [200, 60],
  speculation: [5, 85, 1],
  "split-serving": [3, 22],
  "straggler-step": [100, 64],
  "suppress-boxes": [20, 0.65, 0.7, false],
  "tile-scene": [2, 84, true],
  "track-gap": [24, false, true],
  "value-iteration": [[2, 7, 16, 17], 7],
  "width-transfer": [0.0625, false],
};
for (const [file, { settings }] of Object.entries(labs)) {
  const id = file.split("/")[1] ?? "";
  it(`${id} accepts a solution of the second goal`, () => {
    const answer = solutions[id];
    if (!settings.valid(answer)) throw new Error(`Invalid example: ${id}`);
    // These exercises ask for a different tradeoff from the one that solved the first goal.
    const firstMet = ![
      "average-precision",
      "batch-scheduler",
      "chunk-budget",
      "coalesced-access",
      "duplicate-curve",
      "group-advantage",
      "lamp-timing",
      "mask-builder",
      "noise-scale",
      "optimizer-shards",
      "overlap-timeline",
      "quantize-weights",
      "recompute-timeline",
      "straggler-step",
      "width-transfer",
    ].includes(id);
    expect(settings.second(answer, firstMet)).toBe(true);
  });
}
