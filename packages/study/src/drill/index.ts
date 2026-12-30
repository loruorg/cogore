import { advantageByHand } from "./bank/advantage-by-hand.ts";
import { allReduceTime } from "./bank/all-reduce-time.ts";
import { bandMatchProbability } from "./bank/band-match-probability.ts";
import { batchThatFits } from "./bank/batch-that-fits.ts";
import { bitsPerByte } from "./bank/bits-per-byte.ts";
import { checkpointInterval } from "./bank/checkpoint-interval.ts";
import { clippedObjective } from "./bank/clipped-objective.ts";
import { clusterMtbf } from "./bank/cluster-mtbf.ts";
import { clusterPower } from "./bank/cluster-power.ts";
import { computeOptimalSize } from "./bank/compute-optimal-size.ts";
import { costPerToken } from "./bank/cost-per-token.ts";
import { decodeLimit } from "./bank/decode-limit.ts";
import { epochsPerSource } from "./bank/epochs-per-source.ts";
import { falsePositiveReward } from "./bank/false-positive-reward.ts";
import { flopsPerToken } from "./bank/flops-per-token.ts";
import { gradientNoiseScale } from "./bank/gradient-noise-scale.ts";
import { groupAdvantage } from "./bank/group-advantage.ts";
import { kvCacheSize } from "./bank/kv-cache-size.ts";
import { parameterCount } from "./bank/parameter-count.ts";
import { perplexity } from "./bank/perplexity.ts";
import { pipelineBubble } from "./bank/pipeline-bubble.ts";
import { prefillTime } from "./bank/prefill-time.ts";
import { quantizedSize } from "./bank/quantized-size.ts";
import { questionsForAGap } from "./bank/questions-for-a-gap.ts";
import { rolloutWorkers } from "./bank/rollout-workers.ts";
import { runCost } from "./bank/run-cost.ts";
import { runGoodput } from "./bank/run-goodput.ts";
import { scoreInterval } from "./bank/score-interval.ts";
import { shardingMemory } from "./bank/sharding-memory.ts";
import { speculativeSpeedup } from "./bank/speculative-speedup.ts";
import { startingLoss } from "./bank/starting-loss.ts";
import { storageReadRate } from "./bank/storage-read-rate.ts";
import { tokensPerGpuSecond } from "./bank/tokens-per-gpu-second.ts";
import { trainingDays } from "./bank/training-days.ts";
import type { Drill } from "./drill.ts";

export { type Grade, gradeAnswer, readAnswer } from "./answer.ts";
export type { Draw, Drill, Given } from "./drill.ts";
export { amount, bytes, num } from "./number.ts";
export { type Tried, weakSpots } from "./weak.ts";

/** Every drill, in the order of the training stack. */
export const drills: readonly Drill[] = [
  parameterCount,
  flopsPerToken,
  epochsPerSource,
  bandMatchProbability,
  startingLoss,
  perplexity,
  bitsPerByte,
  computeOptimalSize,
  trainingDays,
  tokensPerGpuSecond,
  gradientNoiseScale,
  shardingMemory,
  allReduceTime,
  pipelineBubble,
  clusterMtbf,
  checkpointInterval,
  runGoodput,
  clusterPower,
  runCost,
  storageReadRate,
  kvCacheSize,
  batchThatFits,
  prefillTime,
  decodeLimit,
  speculativeSpeedup,
  quantizedSize,
  costPerToken,
  scoreInterval,
  questionsForAGap,
  advantageByHand,
  clippedObjective,
  groupAdvantage,
  rolloutWorkers,
  falsePositiveReward,
];

export const drillById = (id: string): Drill | undefined => drills.find((drill) => drill.id === id);
