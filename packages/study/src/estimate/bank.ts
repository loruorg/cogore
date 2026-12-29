import { drillById } from "../drill/index.ts";
import type { Question } from "./question.ts";

// Keep the bank's inputs and arithmetic. Short prompts leave room for the keypad.
const notes = {
  "kv-cache-size": [
    "The cache holds all tokens in one sequence without padding or page overhead.",
    "Longer conversations leave less room for other chats on the same GPU.",
  ],
  "quantized-size": [
    "Every group stores one scale. The weights use packed bits without padding.",
    "The scale data can make a model too large for the last few GB of GPU memory.",
  ],
  "run-cost": [
    "Every GPU stays rented during saves, restarts and other delays.",
    "A lower hourly rate can cost more per run if the cluster loses more time.",
  ],
  "epochs-per-source": [
    "The mix stays fixed throughout training. A full pass through the source counts as one epoch.",
    "A small source can repeat many times even when it forms little of the mix.",
  ],
  "batch-that-fits": [
    "The GPUs pool their memory. Only the weights and KV cache use the available 90%.",
    "This limit tells the scheduler when it must queue new requests.",
  ],
  "all-reduce-time": [
    "A ring scatters and then gathers the data. Latency adds to the transfer time at each step.",
    "A slow reduction leaves GPUs waiting for gradients before the next update.",
  ],
  "cluster-power": [
    "All GPUs run at the stated power. PUE is total site power divided by equipment power.",
    "The site must supply the cooling load as well as the servers.",
  ],
  "decode-limit": [
    "The weights fit across the GPUs. Reads of the weights dominate the time per token.",
    "This upper bound tells you whether faster memory could meet a streaming target.",
    "One chat reads all model weights per output token. If GPU bandwidth adds up, what is the top decode rate?",
  ],
  "training-days": [
    "Each GPU sustains the stated fraction of peak speed, with no downtime.",
    "The run time tells you how early to reserve the cluster.",
  ],
  "prefill-time": [
    "The GPUs split the work evenly. Ignore queue time and the extra cost of attention.",
    "A long prompt can use the entire time budget before the first output token.",
  ],
  "storage-read-rate": [
    "The read factor includes data fetched and then discarded. There are no cache hits.",
    "Below this read rate, GPUs must wait for training data.",
    "How fast must storage deliver training tokens to keep all GPUs busy?",
  ],
  "sharding-memory": [
    "Each GPU gets an equal share of the sharded state. Ignore temporary buffers.",
    "The memory left over sets the space available for activations.",
    "How much state does each GPU store at this ZeRO stage? Count 16-bit weights and gradients, a 32-bit master copy and two 32-bit moments.",
  ],
  "cluster-mtbf": [
    "Each node has a constant failure rate. A replacement is ready immediately.",
    "A large cluster can lose work often even when each node lasts for years.",
  ],
  "pipeline-bubble": [
    "All stages take the same time. The pipeline empties after the last micro-batch.",
    "More micro-batches spread the cost of filling the pipeline over more work.",
  ],
  "cost-per-token": [
    "You pay for every GPU for the full hour. Only output tokens count toward the price.",
    "Idle time raises the minimum price you need to cover GPU rent.",
  ],
  "rollout-workers": [
    "Each step uses the same total number of tokens. All workers run continuously.",
    "Too few workers leave the trainer waiting for samples.",
  ],
  "compute-optimal-size": [
    "The training budget covers one dense run at six FLOPs per parameter per token.",
    "A larger model leaves fewer training tokens in the same compute budget.",
    "Training costs 6 FLOPs per parameter per token. How many parameters can you train at this token ratio?",
  ],
  "tokens-per-gpu-second": [
    "Training costs six FLOPs per parameter per token. MFU is the fraction of peak used for model work.",
    "This rate converts a training token budget into GPU hours.",
  ],
  "checkpoint-interval": [
    "A failure loses half an interval on average. Ignore failures during a save.",
    "Frequent saves waste time, but long gaps make restarts expensive.",
  ],
  "run-goodput": [
    "Saves and failures each cost time. Ignore overlap between these losses.",
    "Goodput converts a training plan into the number of hours you must rent.",
  ],
  "flops-per-token": [
    "The backward pass costs twice the forward pass. Count two FLOPs per multiply and add.",
    "At long context lengths, attention can cost as much as the weight matrices.",
  ],
  "score-interval": [
    "Use the normal approximation for independent pass or fail results.",
    "A wide interval makes a small rise in the score hard to interpret.",
  ],
  "bits-per-byte": [
    "Use the mean number of bytes per token on the same text as the loss.",
    "A cost per byte lets you compare models that split text into different tokens.",
  ],
  "gradient-noise-scale": [
    "Each sequence adds independent noise with zero mean.",
    "Above this batch size, more sequences have less effect on the direction of an update.",
    "When does the noise of a batch mean equal the true gradient norm? Use the RMS distance for one sequence.",
  ],
} as const;

export type BankKind = keyof typeof notes;

export function bankQuestion(kind: BankKind, seed: number): Question {
  const drill = drillById(kind);
  const lesson = drill?.lessons[0];
  if (!drill || !lesson) throw new Error(`Check the drill and lesson for ${kind}.`);
  const { prompt, given, answer, unit, steps } = drill.generate(seed);
  const [assumption, why, short] = notes[kind];
  return { prompt: short ?? prompt, given, answer, unit, steps, lesson, assumption, why };
}
