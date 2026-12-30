import { amount, bytes, dollars, gigabytes, num, type Tool } from "./tool";

const bits = [
  { value: 16, label: "16-bit" },
  { value: 8, label: "8-bit" },
  { value: 4, label: "4-bit" },
];
const count = (id: string, label: string, value: number, max: number, unit?: string) => ({
  id,
  label,
  value,
  min: 1,
  max,
  ...(unit ? { unit } : {}),
});
const share = (id: string, label: string, value: number) => ({
  id,
  label,
  value,
  min: 1,
  max: 100,
  unit: "%",
});

export const kvCache: Tool = {
  id: "kv-cache-calculator",
  title: "KV cache size calculator",
  description:
    "Calculate the KV cache of a language model from its layers, key-value heads, head width, context and precision, and see how many sequences fit.",
  lead: "Enter the shape of the model and the context. You get the cache for one token, for one sequence and for the batch.",
  fields: [
    count("layers", "Layers", 80, 1000),
    count("heads", "Key-value heads", 8, 1024),
    count("width", "Head width", 128, 4096),
    count("context", "Context", 8192, 100_000_000, "tokens"),
    count("sequences", "Sequences", 16, 1_000_000),
    { id: "bits", label: "Precision", value: 16, min: 4, max: 16, choices: bits },
    count("memory", "Free GPU memory", 80, 1_000_000, "GB"),
  ],
  calculate(v) {
    const token = (2 * v.layers * v.heads * v.width * v.bits) / 8;
    const one = token * v.context;
    return {
      rows: [
        { label: "KV cache of the batch", value: gigabytes(one * v.sequences) },
        { label: "One sequence", value: gigabytes(one) },
        { label: "One token", value: bytes(token) },
        {
          label: "Sequences that fit in the free memory",
          value: num(Math.floor((v.memory * 1e9) / one), 6),
        },
      ],
      steps: [
        `One token: 2 × ${v.layers} × ${v.heads} × ${v.width} × ${v.bits / 8} bytes = ${bytes(token)}.`,
        `One sequence: ${bytes(token)} × ${num(v.context, 6)} = ${gigabytes(one)}.`,
        `Batch: ${gigabytes(one)} × ${num(v.sequences, 6)} = ${gigabytes(one * v.sequences)}.`,
      ],
    };
  },
  text: `## The KV cache formula

$$\\text{bytes per token} = 2 \\cdot L \\cdot H_{kv} \\cdot d_{head} \\cdot b$$

The 2 counts keys and values. $L$ is the number of layers, $H_{kv}$ the number of key-value heads, $d_{head}$ the width of one head and $b$ the bytes of one number. Multiply by the tokens in the context and by the sequences in the batch.

The number of query heads is not in the formula, and neither is the feed-forward width. Two models with the same parameter count can differ by 10 times in cache size.

## Find the inputs

A model with grouped-query attention has fewer key-value heads than query heads. Full multi-head attention has the same number of both. Multi-query attention has one. The head width is most often the model width divided by the number of query heads.

Latent attention does not follow this formula: it stores one compressed vector for each token and layer.

## Plan with the tokens that you hold

Divide the free memory by the tokens that a sequence holds now, not by the longest context that you allow. A server that reserves the full context for each request leaves most of its memory empty.`,
  examples: [
    {
      name: "32 layers, 32 KV heads, 8,192 tokens",
      values: { layers: 32, heads: 32, sequences: 1 },
    },
    { name: "32 layers, 8 KV heads, 8,192 tokens", values: { layers: 32, sequences: 1 } },
    { name: "80 layers, 8 KV heads, 8,192 tokens", values: { sequences: 1 } },
    {
      name: "80 layers, 8 KV heads, 131,072 tokens",
      values: { context: 131_072, sequences: 1 },
    },
    {
      name: "80 layers, 8 KV heads, 131,072 tokens, 8-bit",
      values: { context: 131_072, sequences: 1, bits: 8 },
    },
  ],
  faq: [
    {
      question: "How much memory does the KV cache of a 70B model use?",
      answer:
        "With 80 layers, 8 key-value heads of width 128 and 16-bit numbers, each token takes 327,680 bytes. A context of 8,192 tokens takes 2.68 GB for each sequence.",
    },
    {
      question: "Does the batch size change the KV cache?",
      answer:
        "Yes. Each sequence has its own cache, so 16 sequences take 16 times the memory. Sequences with the same prompt start can share the cache of that part.",
    },
    {
      question: "How do I make the KV cache smaller?",
      answer:
        "Use fewer key-value heads or latent attention in the model design. At deployment, store the cache in 8 bits, limit the context or share common prompt prefixes.",
    },
  ],
  lessons: ["kv-cache-memory", "multi-head-variants", "paged-and-prefix-caches"],
  labs: ["kv-sharing", "kv-pages"],
};

export const vram: Tool = {
  id: "llm-vram-calculator",
  title: "LLM VRAM calculator",
  description:
    "Calculate the GPU memory that a language model needs for inference: weights at 3 to 16 bits, KV cache and a reserve, and the number of GPUs.",
  lead: "Weights, KV cache and a reserve for the server make up the memory for inference. Change one input to see which part is the largest.",
  fields: [
    { id: "parameters", label: "Parameters", value: 70, min: 0.01, max: 100_000, unit: "billion" },
    {
      id: "weightBits",
      label: "Weight precision",
      value: 4,
      min: 3,
      max: 16,
      choices: [
        { value: 16, label: "16-bit" },
        { value: 8, label: "8-bit" },
        { value: 6, label: "6-bit" },
        { value: 4, label: "4-bit" },
        { value: 3, label: "3-bit" },
      ],
    },
    count("layers", "Layers", 80, 1000),
    count("heads", "Key-value heads", 8, 1024),
    count("width", "Head width", 128, 4096),
    count("context", "Tokens held by one sequence", 8192, 100_000_000, "tokens"),
    count("sequences", "Sequences at the same time", 8, 1_000_000),
    { id: "cacheBits", label: "Cache precision", value: 16, min: 4, max: 16, choices: bits },
    { id: "reserve", label: "Reserve", value: 10, min: 0, max: 60, unit: "%" },
    count("gpu", "Memory of one GPU", 24, 10_000, "GB"),
  ],
  calculate(v) {
    // A group of 64 quantized weights shares one 16-bit scale.
    const each = v.weightBits < 16 ? v.weightBits + 16 / 64 : 16;
    const weights = (v.parameters * 1e9 * each) / 8;
    const cache = ((2 * v.layers * v.heads * v.width * v.cacheBits) / 8) * v.context * v.sequences;
    const total = (weights + cache) / (1 - v.reserve / 100);
    return {
      rows: [
        { label: "Memory for inference", value: gigabytes(total) },
        { label: "Weights", value: gigabytes(weights) },
        { label: "KV cache", value: gigabytes(cache) },
        { label: "Reserve", value: gigabytes(total - weights - cache) },
        { label: `GPUs with ${num(v.gpu)} GB`, value: num(Math.ceil(total / (v.gpu * 1e9)), 6) },
      ],
      steps: [
        `Weights: ${num(v.parameters)} billion × ${num(each, 4)} bits / 8 = ${gigabytes(weights)}.${v.weightBits < 16 ? " Each group of 64 weights shares one 16-bit scale, which adds 0.25 bits." : ""}`,
        `KV cache: 2 × ${v.layers} × ${v.heads} × ${v.width} × ${v.cacheBits / 8} bytes × ${num(v.context, 6)} tokens × ${num(v.sequences, 6)} = ${gigabytes(cache)}.`,
        `Total: ${gigabytes(weights + cache)} / ${num(1 - v.reserve / 100)} = ${gigabytes(total)}.`,
      ],
    };
  },
  text: `## What uses GPU memory in inference

The weights take the parameters times the bits of one weight, divided by 8. At 16 bits, a model takes 2 GB for each billion parameters. At 4 bits, it takes a little more than half a GB, because each group of quantized weights also stores a scale.

The KV cache grows with each token and each sequence. For one user with a short chat it is small. For many users with long documents it can be larger than the weights.

The reserve covers activations, communication buffers and the memory allocator. Keep about 10 percent.

## More than one GPU

The number of GPUs in the result is the smallest one by memory. A real split needs a number that divides the layers or the heads of the model, and each GPU also holds its own buffers. Test the layout before you buy hardware.

## Fast enough is a different question

Memory says if the model runs. Speed depends on memory bandwidth in decode and on compute in prefill. A model that fills the memory leaves no room for a larger batch.`,
  examples: [
    { name: "8B, 32 layers, 16-bit", values: { parameters: 8, layers: 32, weightBits: 16 } },
    { name: "8B, 32 layers, 4-bit", values: { parameters: 8, layers: 32 } },
    { name: "34B, 48 layers, 4-bit", values: { parameters: 34, layers: 48 } },
    { name: "70B, 80 layers, 4-bit", values: {} },
    { name: "70B, 80 layers, 16-bit", values: { weightBits: 16 } },
  ],
  faq: [
    {
      question: "How much VRAM does a 70B model need?",
      answer:
        "The weights take 140 GB at 16 bits and about 37 GB at 4 bits. Add the KV cache: 2.68 GB for each sequence of 8,192 tokens with 80 layers and 8 key-value heads.",
    },
    {
      question: "How much VRAM does an 8B model need?",
      answer:
        "The weights take 16 GB at 16 bits and about 4.25 GB at 4 bits. The KV cache and a reserve of 10 percent come on top.",
    },
    {
      question: "Is training memory the same?",
      answer:
        "No. Training also stores gradients, optimizer state and activations. With AdamW and mixed precision, the state alone is 16 bytes for each parameter.",
    },
  ],
  lessons: ["quantized-inference", "kv-cache-memory", "multi-gpu-serving"],
  labs: ["quantize-weights", "kv-sharing"],
};

export const inferenceCost: Tool = {
  id: "llm-inference-cost-calculator",
  title: "LLM inference cost calculator",
  description:
    "Calculate the cost of one million output tokens on your own GPUs from the GPU price, the speed of the server and the share of time it is busy.",
  lead: "Compare your own GPUs with an API price. Utilization has as much effect as speed.",
  fields: [
    count("gpus", "GPUs in one replica", 8, 100_000),
    { id: "price", label: "Price of a GPU hour", value: 2.5, min: 0.01, max: 1000, unit: "USD" },
    count("speed", "Speed of the replica at full load", 12_000, 1e9, "tokens/s"),
    share("use", "Utilization", 40),
    count("tokens", "Output tokens in a month", 2000, 1e9, "million"),
  ],
  calculate(v) {
    const hourly = v.gpus * v.price;
    const sold = (v.speed * 3600 * v.use) / 100;
    const million = (hourly / sold) * 1e6;
    const replicas = (v.tokens * 1e6) / (sold * 730);
    return {
      rows: [
        { label: "Cost of 1 million output tokens", value: dollars(million) },
        { label: "One replica in a month", value: dollars(hourly * 730) },
        { label: "Replicas for the month", value: num(Math.max(1, Math.ceil(replicas)), 6) },
        { label: "Same cost at 100% utilization", value: dollars((million * v.use) / 100) },
      ],
      steps: [
        `The replica costs ${num(v.gpus)} × ${v.price} = ${dollars(hourly)} an hour.`,
        `It makes ${num(v.speed)} × 3,600 × ${v.use / 100} = ${num(sold)} tokens an hour.`,
        `${dollars(hourly)} / ${num(sold / 1e6)} million = ${dollars(million)} for 1 million tokens.`,
      ],
    };
  },
  text: `## The formula

$$\\text{cost of a million tokens} = \\frac{\\text{GPUs} \\cdot \\text{price per hour}}{\\text{tokens/s} \\cdot 3600 \\cdot \\text{utilization}} \\cdot 10^6$$

Measure the speed of the replica at the latency that your users accept. A larger batch gives more tokens each second, but each user waits longer for the next token.

## Utilization decides the price

A GPU costs the same in an hour with no traffic. Traffic has a daily cycle, and you size the servers for the peak, so the average load is far below 100 percent. At 40 percent utilization a token costs 2.5 times as much as at full load.

## What the result leaves out

The formula counts GPUs only. Add the work of the team that runs the servers, the storage, the network and the spare replica that covers a failure. Input tokens also use GPU time: a long prompt with a short answer costs more for each output token.`,
  examples: [
    { name: "8 GPUs, 12,000 tokens/s, 20% busy", values: { use: 20 } },
    { name: "8 GPUs, 12,000 tokens/s, 40% busy", values: {} },
    { name: "8 GPUs, 12,000 tokens/s, 80% busy", values: { use: 80 } },
    { name: "1 GPU, 800 tokens/s, 40% busy", values: { gpus: 1, speed: 800 } },
  ],
  faq: [
    {
      question: "How do I calculate the cost of 1 million tokens?",
      answer:
        "Divide the price of the server for one hour by the tokens that it makes in that hour. Use the real number of tokens, with idle time included.",
    },
    {
      question: "When are own GPUs cheaper than an API?",
      answer:
        "When the cost here is below the API price at your real utilization. With little or uneven traffic, the idle hours most often make own GPUs more expensive.",
    },
  ],
  lessons: ["cost-per-token", "latency-and-goodput", "continuous-batching"],
  labs: ["batch-scheduler", "load-latency"],
};

export const parameters: Tool = {
  id: "llm-parameter-calculator",
  title: "LLM parameter and FLOPs calculator",
  description:
    "Count the parameters of a transformer from its width, layers, heads, feed-forward width and vocabulary, and get the training FLOPs for each token.",
  lead: "The count is for a decoder with a SwiGLU feed-forward block and no bias terms, the most common shape of an open language model.",
  fields: [
    count("width", "Model width", 4096, 1_000_000),
    count("layers", "Layers", 32, 10_000),
    count("hidden", "Feed-forward width", 14_336, 10_000_000),
    count("heads", "Key-value heads", 8, 10_000),
    count("head", "Head width", 128, 100_000),
    count("vocabulary", "Vocabulary", 128_000, 100_000_000, "tokens"),
    {
      id: "tables",
      label: "Embeddings",
      value: 2,
      min: 1,
      max: 2,
      choices: [
        { value: 2, label: "Separate input and output" },
        { value: 1, label: "Shared" },
      ],
    },
    count("context", "Training context", 8192, 100_000_000, "tokens"),
  ],
  calculate(v) {
    const attention = 2 * v.width ** 2 + 2 * v.width * v.heads * v.head;
    const feed = 3 * v.width * v.hidden;
    const blocks = v.layers * (attention + feed);
    const tables = v.tables * v.vocabulary * v.width;
    const all = blocks + tables;
    const mix = 12 * v.layers * v.width * v.context;
    return {
      rows: [
        { label: "Parameters", value: num(all) },
        { label: "Attention", value: num(v.layers * attention) },
        { label: "Feed-forward", value: num(v.layers * feed) },
        { label: "Embeddings", value: num(tables) },
        { label: "Training FLOPs for one token", value: num(6 * all + mix) },
        { label: "Weights at 16 bits", value: gigabytes(all * 2) },
      ],
      steps: [
        `Attention of one layer: 2 × ${num(v.width, 6)}² + 2 × ${num(v.width, 6)} × ${v.heads} × ${v.head} = ${num(attention)}.`,
        `Feed-forward of one layer: 3 × ${num(v.width, 6)} × ${num(v.hidden, 6)} = ${num(feed)}.`,
        `All layers: ${v.layers} × ${num(attention + feed)} = ${num(blocks)}.`,
        `Embeddings: ${v.tables} × ${num(v.vocabulary, 6)} × ${num(v.width, 6)} = ${num(tables)}.`,
        `FLOPs: 6 × ${num(all)} + 12 × ${v.layers} × ${num(v.width, 6)} × ${num(v.context, 6)} = ${num(6 * all + mix)}.`,
      ],
    };
  },
  text: `## Count the parameters

Each layer has four attention matrices and three feed-forward matrices. The query and output matrices have the full width on both sides. The key and value matrices are smaller when several query heads share one key-value head.

$$\\text{layer} = 2d^2 + 2 d \\, H_{kv} \\, d_{head} + 3 d \\, d_{ff}$$

Here $d$ is the model width and $d_{ff}$ the feed-forward width. The formula needs query heads that together span the full width. Normalization adds a few thousand parameters, which the result leaves out.

## Count the FLOPs

A training token costs about 6 FLOPs for each parameter: 2 in the forward pass and 4 in the backward pass. Attention scores add $12 \\cdot L \\cdot d \\cdot T$ for a context of $T$ tokens. At a short context this term is small. At 100,000 tokens it can be larger than all the rest.

A mixture of experts model needs two counts: all parameters for the memory, and only the experts that a token uses for the FLOPs.`,
  examples: [
    {
      name: "Width 2,048, 24 layers",
      values: { width: 2048, layers: 24, hidden: 5632, vocabulary: 32_000 },
    },
    { name: "Width 4,096, 32 layers", values: {} },
    { name: "Width 5,120, 40 layers", values: { width: 5120, layers: 40, hidden: 13_824 } },
    { name: "Width 8,192, 80 layers", values: { width: 8192, layers: 80, hidden: 28_672 } },
  ],
  faq: [
    {
      question: "How many parameters does a transformer layer have?",
      answer:
        "With width 4,096, feed-forward width 14,336 and 8 key-value heads of width 128, one layer has about 218 million parameters. The feed-forward block has 81 percent of them.",
    },
    {
      question: "How many FLOPs does one training token need?",
      answer:
        "About 6 times the number of parameters, plus the attention term of 12 × layers × width × context. An 8 billion parameter model needs about 61 billion FLOPs for each token at a context of 8,192.",
    },
  ],
  lessons: ["count-parameters-and-flops", "feed-forward-and-gating", "multi-head-variants"],
  labs: ["parameter-map"],
};

const day = 86_400;
export const trainingCost: Tool = {
  id: "llm-training-cost-calculator",
  title: "LLM training cost and time calculator",
  description:
    "Calculate how many days and how much money a pretraining run needs from parameters, tokens, GPUs, utilization, goodput and the price of a GPU hour.",
  lead: "Enter the model, the data and the cluster. The result is for one run that ends well, with no tests before it.",
  fields: [
    { id: "parameters", label: "Parameters", value: 70, min: 0.01, max: 100_000, unit: "billion" },
    {
      id: "tokens",
      label: "Training tokens",
      value: 15,
      min: 0.001,
      max: 10_000,
      unit: "trillion",
    },
    count("gpus", "GPUs", 4096, 10_000_000),
    count("peak", "Peak of one GPU", 1000, 1_000_000, "TFLOP/s"),
    share("use", "MFU", 40),
    share("goodput", "Goodput", 90),
    { id: "price", label: "Price of a GPU hour", value: 2, min: 0.01, max: 1000, unit: "USD" },
  ],
  calculate(v) {
    const work = 6 * v.parameters * 1e9 * v.tokens * 1e12;
    const rate = (v.gpus * v.peak * 1e12 * v.use) / 100;
    const pure = work / rate / day;
    const wall = pure / (v.goodput / 100);
    const hours = wall * 24 * v.gpus;
    return {
      rows: [
        { label: "Cost of the run", value: dollars(hours * v.price) },
        { label: "Time on the clock", value: amount(wall, "days") },
        { label: "GPU hours", value: num(hours) },
        { label: "Compute", value: amount(work, "FLOP") },
        {
          label: "Tokens per GPU and second",
          value: num(rate / v.gpus / (6 * v.parameters * 1e9)),
        },
      ],
      steps: [
        `Work: 6 × ${num(v.parameters * 1e9)} × ${num(v.tokens * 1e12)} = ${amount(work, "FLOP")}.`,
        `Real speed: ${num(v.gpus, 6)} × ${num(v.peak * 1e12)} × ${v.use / 100} = ${amount(rate, "FLOP/s")}.`,
        `Pure training: ${amount(pure, "days")}. With goodput: ${num(pure)} / ${v.goodput / 100} = ${amount(wall, "days")}.`,
        `Cost: ${num(hours)} GPU hours × ${v.price} = ${dollars(hours * v.price)}.`,
      ],
    };
  },
  text: `## The formula

$$\\text{days} = \\frac{6 \\cdot N \\cdot T}{\\text{GPUs} \\cdot \\text{peak} \\cdot \\text{MFU} \\cdot \\text{goodput} \\cdot 86{,}400}$$

$N$ is the number of parameters and $T$ the number of training tokens. A dense model needs about 6 FLOPs for each parameter and token. For a mixture of experts model, enter the parameters that one token uses.

## MFU and goodput

MFU is the share of the peak speed that the training math really uses. A tuned run on a large cluster gets 30 to 50 percent. Use the peak for the number format in which you train.

Goodput is the share of the clock that moves the run forward. Failures, restarts and lost steps take the rest. Both have the same effect on the bill as a higher price.

## What the result leaves out

One successful run is only a part of the budget. Small runs for the scaling law, failed runs, data processing, evaluation, storage and post-training come on top.`,
  examples: [
    { name: "8B, 15 trillion tokens, 1,024 GPUs", values: { parameters: 8, gpus: 1024 } },
    {
      name: "34B, 10 trillion tokens, 2,048 GPUs",
      values: { parameters: 34, tokens: 10, gpus: 2048 },
    },
    { name: "70B, 15 trillion tokens, 4,096 GPUs", values: {} },
    { name: "70B, 15 trillion tokens, 4,096 GPUs, MFU 50%", values: { use: 50 } },
  ],
  faq: [
    {
      question: "How long does it take to train a 70B model?",
      answer:
        "On 15 trillion tokens with 4,096 GPUs of 1 PFLOP/s, an MFU of 40 percent and a goodput of 90 percent, the run takes 49.4 days and 4.86 million GPU hours.",
    },
    {
      question: "Do twice as many GPUs halve the cost?",
      answer:
        "No. They halve the time at best. The GPU hours stay the same, and they rise when communication lowers the MFU or more failures lower the goodput.",
    },
  ],
  lessons: ["run-planning", "capacity-and-cost", "goodput-and-failure-math"],
  labs: ["run-planner", "failure-goodput"],
};

export const scaling: Tool = {
  id: "scaling-law-calculator",
  title: "Chinchilla scaling law calculator",
  description:
    "Find the model size and the number of training tokens for a compute budget, with the Chinchilla ratio of 20 tokens per parameter or your own ratio.",
  lead: "Enter the cluster time that you can pay for. You get the size of the model and the tokens to train it on.",
  fields: [
    count("gpus", "GPUs", 1024, 10_000_000),
    count("days", "Days of pure training", 30, 10_000),
    count("peak", "Peak of one GPU", 1000, 1_000_000, "TFLOP/s"),
    share("use", "MFU", 40),
    count("ratio", "Tokens per parameter", 20, 100_000),
  ],
  calculate(v) {
    const compute = (v.gpus * v.days * day * v.peak * 1e12 * v.use) / 100;
    const size = Math.sqrt(compute / (6 * v.ratio));
    return {
      rows: [
        { label: "Parameters", value: num(size) },
        { label: "Training tokens", value: num(size * v.ratio) },
        { label: "Compute", value: amount(compute, "FLOP") },
        { label: "Weights at 16 bits", value: gigabytes(size * 2) },
      ],
      steps: [
        `Compute: ${num(v.gpus, 6)} × ${num(v.days)} × 86,400 s × ${num(v.peak * 1e12)} × ${v.use / 100} = ${amount(compute, "FLOP")}.`,
        `Tokens are ${num(v.ratio)} × N, so the compute is 6 × N × ${num(v.ratio)} × N = ${num(6 * v.ratio)} × N².`,
        `N = √(${num(compute)} / ${num(6 * v.ratio)}) = ${num(size)}.`,
      ],
    };
  },
  text: `## The rule

Training costs about 6 FLOPs for each parameter and token. With a fixed number $r$ of tokens per parameter, the compute is $C = 6 r N^2$, so

$$N = \\sqrt{\\frac{C}{6r}}$$

The ratio of about 20 tokens per parameter is known as Chinchilla scaling. It gives a loss near the minimum for the training compute alone.

## Why real models use a larger ratio

The rule counts the training run and not the use of the model. A smaller model that trains on more tokens has almost the same loss and costs less for each answer. Many models that serve a lot of traffic train on 100 to several hundred tokens per parameter.

The size grows with the square root of the budget: 100 times the compute gives a model that is 10 times larger, on 10 times the tokens.

## Fit your own law

The best ratio depends on the data and the architecture. Train small models at several sizes, fit the loss, and predict the large run from the fit.`,
  examples: [
    { name: "256 GPUs, 30 days, ratio 20", values: { gpus: 256 } },
    { name: "1,024 GPUs, 30 days, ratio 20", values: {} },
    { name: "1,024 GPUs, 30 days, ratio 200", values: { ratio: 200 } },
    { name: "16,384 GPUs, 90 days, ratio 20", values: { gpus: 16_384, days: 90 } },
  ],
  faq: [
    {
      question: "What is the Chinchilla ratio?",
      answer:
        "It is about 20 training tokens for each parameter. At this ratio a dense model gets the lowest loss for its training compute.",
    },
    {
      question: "How many tokens do I need for a 7B model?",
      answer:
        "At 20 tokens per parameter, 140 billion tokens. Models of this size often train on trillions of tokens, because a small model that trains longer is cheaper to serve than a larger one.",
    },
  ],
  lessons: ["compute-optimal-training", "scaling-laws", "small-scale-proxies"],
  labs: ["scaling-explorer", "scaling-fit"],
};

const stages = [
  { whole: 16, shared: 0 },
  { whole: 4, shared: 12 },
  { whole: 2, shared: 14 },
  { whole: 0, shared: 16 },
] as const;
export const trainingMemory: Tool = {
  id: "training-memory-calculator",
  title: "ZeRO training memory calculator",
  description:
    "Calculate the GPU memory of weights, gradients and AdamW state in data-parallel training, with no sharding and with ZeRO stage 1, 2 and 3.",
  lead: "Weights and gradients are 16-bit. The master weights and both AdamW moments are 32-bit. That is 16 bytes for each parameter before activations.",
  fields: [
    { id: "parameters", label: "Parameters", value: 7, min: 0.01, max: 100_000, unit: "billion" },
    count("gpus", "GPUs", 8, 1_000_000),
    {
      id: "stage",
      label: "ZeRO stage",
      value: 3,
      min: 0,
      max: 3,
      choices: [
        { value: 0, label: "No sharding" },
        { value: 1, label: "Stage 1: optimizer state" },
        { value: 2, label: "Stage 2: and gradients" },
        { value: 3, label: "Stage 3: and weights" },
      ],
    },
    count("gpu", "Memory of one GPU", 80, 10_000, "GB"),
  ],
  calculate(v) {
    const size = v.parameters * 1e9;
    const on = (stage: number) => {
      const { whole, shared } = stages[stage] ?? stages[0];
      return size * (whole + shared / v.gpus);
    };
    const { whole, shared } = stages[v.stage] ?? stages[0];
    const left = v.gpu * 1e9 - on(v.stage);
    return {
      rows: [
        { label: "State on each GPU", value: gigabytes(on(v.stage)) },
        {
          label: "Left for activations",
          value: left > 0 ? gigabytes(left) : `None: ${gigabytes(-left)} too much`,
        },
        { label: "No sharding", value: gigabytes(on(0)) },
        { label: "ZeRO stage 1", value: gigabytes(on(1)) },
        { label: "ZeRO stage 2", value: gigabytes(on(2)) },
        { label: "ZeRO stage 3", value: gigabytes(on(3)) },
      ],
      steps: [
        "One parameter: 2 bytes of weight, 2 of gradient, 4 of master weight and 8 of moments. Together 16 bytes.",
        `Each GPU holds ${whole} + ${shared} / ${num(v.gpus, 6)} = ${num(whole + shared / v.gpus)} bytes for each parameter.`,
        `${num(size)} × ${num(whole + shared / v.gpus)} bytes = ${gigabytes(on(v.stage))}.`,
      ],
    };
  },
  text: `## What each stage splits

| Stage | Whole on each GPU | Split over the GPUs |
|---|---|---|
| None | 16 bytes | 0 bytes |
| 1 | 4 bytes: weights and gradients | 12 bytes: master weights and moments |
| 2 | 2 bytes: weights | 14 bytes |
| 3 | 0 bytes | 16 bytes |

The numbers are bytes for each parameter with AdamW and mixed precision. Stage 3 is the idea behind fully sharded data parallelism (FSDP).

## The price of stage 3

Stage 3 has no full copy of the weights, so each layer gathers them before its forward and its backward pass. That needs a fast network. Stages 1 and 2 send about the same data as plain data parallelism.

## Activations come on top

The result has no activations. They grow with the batch, the context and the number of layers. When they do not fit, use a smaller batch with gradient accumulation, or drop some activations and compute them again in the backward pass.`,
  examples: [
    { name: "7B on 8 GPUs, no sharding", values: { stage: 0 } },
    { name: "7B on 8 GPUs, stage 1", values: { stage: 1 } },
    { name: "7B on 8 GPUs, stage 3", values: {} },
    { name: "70B on 64 GPUs, stage 3", values: { parameters: 70, gpus: 64 } },
  ],
  faq: [
    {
      question: "How much GPU memory do I need to train a 7B model?",
      answer:
        "Weights, gradients and AdamW state take 112 GB in total. With ZeRO stage 3 on 8 GPUs, each GPU holds 14 GB of it. Activations need more memory on top.",
    },
    {
      question: "What is the difference between ZeRO stage 2 and stage 3?",
      answer:
        "Stage 2 splits the optimizer state and the gradients. Stage 3 also splits the weights, so no GPU has a full copy and each layer needs more communication.",
    },
  ],
  lessons: ["sharded-optimizers", "memory-budget-of-a-step", "activation-checkpointing"],
  labs: ["optimizer-shards", "recompute-timeline"],
};

export const checkpoint: Tool = {
  id: "checkpoint-interval-calculator",
  title: "Checkpoint interval calculator",
  description:
    "Find how often a training run must save a checkpoint from the time of one save, the number of nodes and how long a node runs between failures.",
  lead: "Frequent checkpoints waste time on saves. Rare checkpoints lose more work at each failure. The best interval is between them.",
  fields: [
    { id: "save", label: "Time of one save", value: 2, min: 0.01, max: 10_000, unit: "min" },
    count("nodes", "Nodes", 512, 10_000_000),
    count("life", "Hours between failures of one node", 20_000, 1e9, "h"),
    { id: "restart", label: "Time of a restart", value: 10, min: 0, max: 10_000, unit: "min" },
  ],
  calculate(v) {
    const between = (v.life * 60) / v.nodes;
    const interval = Math.sqrt(2 * v.save * between);
    const lost = v.save / interval + (interval / 2 + v.restart) / between;
    return {
      rows: [
        { label: "Time between saves", value: amount(interval, "min") },
        { label: "Time between failures of the cluster", value: amount(between / 60, "h") },
        { label: "Lost to saves", value: amount((100 * v.save) / interval, "%") },
        {
          label: "Lost to failures",
          value: amount((100 * (interval / 2 + v.restart)) / between, "%"),
        },
        { label: "Goodput", value: amount(Math.max(0, 100 * (1 - lost)), "%") },
      ],
      steps: [
        `The cluster fails every ${num(v.life, 6)} / ${num(v.nodes, 6)} = ${amount(between / 60, "h")}, or ${amount(between, "min")}.`,
        `√(2 × ${v.save} × ${num(between)}) = ${amount(interval, "min")}.`,
        `A failure loses half an interval and the restart: ${num(interval / 2)} + ${num(v.restart)} = ${amount(interval / 2 + v.restart, "min")}.`,
      ],
    };
  },
  text: `## The formula

$$\\text{interval} = \\sqrt{2 \\cdot \\text{save time} \\cdot \\text{MTBF}}$$

MTBF is the mean time between failures of the whole cluster. The share of time that a run loses is the save time divided by the interval, plus half an interval divided by the MTBF. The sum is smallest at the square root.

## A large cluster fails often

A synchronous run stops when one node fails, so the MTBF of the cluster is the MTBF of a node divided by the number of nodes. A node that fails once in 20,000 hours is good. With 512 of them, the cluster fails every 39 hours. With 16,384, it fails every 73 minutes.

## A faster save helps twice

The interval grows with the square root of the save time. A save that is 4 times faster lets you save twice as often, so each failure also loses half as much work. A save that runs in the background while training goes on counts only with the time for which it stops the step.`,
  examples: [
    { name: "512 nodes, 2 min save", values: {} },
    { name: "512 nodes, 30 s save", values: { save: 0.5 } },
    { name: "4,096 nodes, 2 min save", values: { nodes: 4096 } },
    { name: "16,384 nodes, 30 s save", values: { nodes: 16_384, save: 0.5 } },
  ],
  faq: [
    {
      question: "How often do I save a checkpoint?",
      answer:
        "Take the square root of 2 × save time × time between failures. With a save of 2 minutes and a failure every 39 hours, save about every 97 minutes.",
    },
    {
      question: "How do I get the MTBF of my cluster?",
      answer:
        "Divide the hours that the cluster ran by the number of failures that stopped the job. Use the last weeks, because new hardware fails more often in its first months.",
    },
  ],
  lessons: ["goodput-and-failure-math", "distributed-checkpoints", "checkpoint-storage"],
  labs: ["failure-goodput"],
};
