/**
 * The life of a language model as the landing page shows it: eight stages, each with a small
 * motion graphic of its one idea and links into its lessons. The still picture is the state
 * that the page has without motion. stages.css moves the parts.
 */
export interface Stage {
  id: string;
  title: string;
  line: string;
  /** Tracks whose lessons count for the stage. None: the stage before it counts them. */
  tracks: readonly string[];
  /** Lesson ID and the short name of its subject. */
  topics: readonly (readonly [lesson: string, name: string])[];
  art: string;
}

const block = (x: number, y: number, size: number, kind = "", more = "") =>
  `<rect class="${kind}" x="${x}" y="${y}" width="${size}" height="${size}" rx="${size * 0.22}" ${more}/>`;
const svg = (name: string, body: string) =>
  `<svg class="stage-art stage-${name}" viewBox="0 0 200 140" aria-hidden="true" focusable="false">${body}</svg>`;
const delay = (seconds: number) => `style="--at:${seconds}s"`;

/** Pages fall on a sieve. Good ones go through and pile up, the others roll off. */
const sieve = svg(
  "data",
  [0, 1, 2, 3, 4, 5].map((i) => block(38 + i * 21, 112, 18, "solid")).join("") +
    [0, 1, 2, 3].map((i) => block(59 + i * 21, 91, 18, "solid")).join("") +
    `<path class="line" d="M24 66H60M76 66H92M108 66H124M140 66H176"/>` +
    block(59, 30, 18, "solid pass", delay(0)) +
    block(91, 12, 18, "dim drop", delay(0.7)) +
    block(123, 34, 18, "solid pass", delay(1.3)),
);
/** One word becomes three tokens and one word again. */
const tokens = svg(
  "tokens",
  `<g class="left"><rect class="solid" x="16" y="46" width="48" height="48" rx="12"/><text x="40" y="76">pre</text></g>` +
    `<g><rect class="solid" x="70" y="46" width="66" height="48" rx="12"/><text x="103" y="76">train</text></g>` +
    `<g class="right"><rect class="solid" x="142" y="46" width="44" height="48" rx="12"/><text x="164" y="76">ing</text></g>`,
);
/** The last token looks back at the ones before it, at some more than at others. */
const attention = svg(
  "attention",
  [
    [28, 3, 0.9],
    [64, 11, 0.3],
    [100, 2, 0.6],
    [136, 6, 0],
  ]
    .map(
      ([x = 0, width, at = 0]) =>
        `<path class="look" style="--at:${at}s;stroke-width:${width}" pathLength="1" d="M172 96Q${(172 + x) / 2} ${96 - 34 - (172 - x) * 0.75} ${x} 96"/>`,
    )
    .join("") +
    [28, 64, 100, 136].map((x) => block(x - 13, 100, 26, "mid")).join("") +
    block(159, 100, 26, "solid"),
);
/** A step that is a little too long, then shorter ones, down to the lowest point. */
const descent = svg(
  "descent",
  `<path class="line" d="M14 24C40 24 52 116 96 116S150 44 186 44"/><circle class="solid ball" r="13"/>`,
);
/** Gradients go around a ring until every node has the sum. */
const ring = svg(
  "ring",
  `<path class="line" d="M62 30H138A10 10 0 0 1 148 40V100A10 10 0 0 1 138 110H62A10 10 0 0 1 52 100V40A10 10 0 0 1 62 30Z"/>` +
    [
      [34, 12, 0],
      [130, 12, 0.8],
      [130, 92, 1.6],
      [34, 92, 2.4],
    ]
      .map(([x = 0, y = 0, at = 0]) => block(x, y, 36, "node", delay(at)))
      .join("") +
    `<circle class="solid runner" r="8"/>`,
);
/** Two scores with their error. The gap is real only when the ranges part. */
const scores = svg(
  "scores",
  `<rect class="mid" x="46" y="58" width="40" height="70" rx="9"/><rect class="solid" x="114" y="34" width="40" height="94" rx="9"/>` +
    `<path class="line whisker" d="M66 44V72M56 44H76M56 72H76"/><path class="line whisker upper" d="M134 20V48M124 20H144M124 48H144"/>`,
);
/** Two answers. The better one is chosen, and the model moves to it. */
const choice = svg(
  "choice",
  `<g class="answer lost"><rect class="soft" x="20" y="22" width="126" height="42" rx="13"/><path class="line" d="M36 37H118M36 50H92"/></g>` +
    `<g class="answer won"><rect class="solid" x="20" y="76" width="126" height="42" rx="13"/><path class="line cut" d="M36 91H126M36 104H104"/></g>` +
    `<path class="tick" pathLength="1" d="M160 97L170 107L188 85"/>`,
);
/** Requests of different length share one batch. A free slot takes the next one. */
const batch = svg(
  "batch",
  [20, 56, 92]
    .map(
      (y, row) =>
        `<rect class="soft" x="16" y="${y}" width="168" height="26" rx="9"/><g class="stream" ${delay(row * -1.1)}>${[
          0, 1, 2, 3, 4, 5,
        ]
          .slice(0, [6, 4, 5][row])
          .map((i) => block(20 + i * 27, y + 4, 18, i === 0 ? "mid" : "solid", `style="--i:${i}"`))
          .join("")}</g>`,
    )
    .join(""),
);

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
    art: sieve,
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
    art: tokens,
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
    art: attention,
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
    art: descent,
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
    art: ring,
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
    art: scores,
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
    art: choice,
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
    art: batch,
  },
];
