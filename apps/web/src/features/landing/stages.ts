import {
  architecture,
  data,
  distributed,
  evaluation,
  inference,
  optimization,
  type Picture,
  postTraining,
  tokens,
} from "./stage-art";

/**
 * The life of a language model as the landing page shows it: eight stages, each with a motion
 * graphic of its one idea (stage-art) and links into its lessons.
 */
export interface Stage {
  id: string;
  title: string;
  line: string;
  /** Tracks whose lessons count for the stage. None: the stage before it counts them. */
  tracks: readonly string[];
  /** Lesson ID and the short name of its subject. */
  topics: readonly (readonly [lesson: string, name: string])[];
  picture: Picture;
}

export const stages: readonly Stage[] = [
  {
    id: "data",
    title: "Data",
    line: "Turn a web crawl into text worth learning from.",
    tracks: ["data"],
    topics: [
      ["web-crawl-to-text", "Web crawls"],
      ["quality-filters", "Quality filters"],
      ["exact-and-near-duplicates", "Deduplication"],
      ["synthetic-pretraining-data", "Synthetic data"],
      ["data-mixtures", "Data mixtures"],
    ],
    picture: data,
  },
  {
    id: "tokens",
    title: "Tokenizer",
    line: "Cut text into the pieces a model reads.",
    tracks: [],
    topics: [
      ["byte-pair-encoding", "Byte-pair encoding"],
      ["tokenizer-design", "Tokenizer design"],
      ["packing-and-document-masks", "Packing and masks"],
      ["deterministic-data-loading", "Data loading"],
    ],
    picture: tokens,
  },
  {
    id: "architecture",
    title: "Architecture",
    line: "Build a decoder and count every parameter in it.",
    tracks: ["architecture", "networks"],
    topics: [
      ["attention-math", "Attention"],
      ["rotary-positions", "Rotary positions"],
      ["mixture-of-experts", "Mixture of experts"],
      ["latent-attention", "Latent attention"],
      ["linear-attention-and-state-space", "State space models"],
    ],
    picture: architecture,
  },
  {
    id: "optimization",
    title: "Training",
    line: "Choose the optimizer and the schedule, and keep the loss falling.",
    tracks: ["pretraining"],
    topics: [
      ["adamw", "AdamW"],
      ["learning-rate-schedules", "Learning rate schedules"],
      ["scaling-laws", "Scaling laws"],
      ["width-scaling-and-mup", "Width scaling"],
      ["loss-spikes-and-divergence", "Loss spikes"],
    ],
    picture: optimization,
  },
  {
    id: "distributed",
    title: "Thousands of GPUs",
    line: "Split one model over a cluster and survive its failures.",
    tracks: ["distributed", "cluster", "hardware"],
    topics: [
      ["sharded-optimizers", "Sharded training"],
      ["tensor-parallelism", "Tensor parallelism"],
      ["pipeline-parallelism", "Pipelines"],
      ["distributed-checkpoints", "Checkpoints"],
      ["roofline-model", "GPU performance"],
    ],
    picture: distributed,
  },
  {
    id: "evaluation",
    title: "Evaluation",
    line: "Find out whether the new model is better, or only lucky.",
    tracks: ["evaluation"],
    topics: [
      ["evaluation-design", "Design an evaluation"],
      ["sample-size-and-power", "Is the gap real"],
      ["benchmark-contamination", "Contamination"],
      ["model-judges", "Model judges"],
    ],
    picture: evaluation,
  },
  {
    id: "post-training",
    title: "Fine-tuning and RL",
    line: "Turn a base model into an assistant that reasons.",
    tracks: ["post-training", "rl", "environments"],
    topics: [
      ["supervised-fine-tuning", "Supervised fine-tuning"],
      ["low-rank-adapters", "LoRA"],
      ["direct-preference-optimization", "DPO"],
      ["group-relative-policy-optimization", "GRPO"],
      ["reward-hacking", "Reward hacking"],
    ],
    picture: postTraining,
  },
  {
    id: "inference",
    title: "Serving",
    line: "Answer thousands of people fast, at a price that works.",
    tracks: ["inference"],
    topics: [
      ["kv-cache-memory", "KV cache"],
      ["continuous-batching", "Continuous batching"],
      ["speculative-decoding", "Speculative decoding"],
      ["quantized-inference", "Quantization"],
      ["cost-per-token", "Cost per token"],
    ],
    picture: inference,
  },
];
