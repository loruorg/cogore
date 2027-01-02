---
description: How many GPU hours to train a 70B model? At 40% MFU, 1.4T tokens take about 413,000 H100 SXM GPU hours. That’s 16.8 days on 1,024 GPUs. Compare cluster sizes.
faq:
  - answer: "That fraction alone can't predict GPU hours because every forward pass still uses the base weights. LoRA (arXiv:2106.09685) freezes those weights and trains low-rank adapters. Count tokens across all fine-tuning passes and use tokens/s per GPU measured with your adapter setup, sequence length and GPU layout."
    question: Can I estimate LoRA GPU hours from the fraction of trainable weights?
  - answer: "Count only tokens you process after the checkpoint. Don't Stop Pretraining (arXiv:2004.10964) describes a second phase of pretraining on domain-specific text. Scaling Laws for Neural Language Models estimates work per token, so count each token twice if you make two passes."
    question: Do I count the original training tokens when I continue pretraining?
  - answer: "Recalculate throughput using NVIDIA's H200 SXM or HGX B200 specifications and state your assumed MFU. The H200's 4.8 TB/s rating describes HBM3e memory bandwidth, not compute throughput. Divide training FLOPs by (dense BF16 peak FLOP/s per GPU × MFU) and convert seconds to hours."
    question: Can I reuse H100 throughput for H200 or B200 GPUs?
image: /blog/gpu-hours-seventy-billion-model/featured-4051bb436694.webp
image_alt: Illustration for How many GPU hours are needed to train a 70B model?
publishDate: "2027-01-02"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/gpu-hours-seventy-billion-model#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q183484\",\"@type\":\"Thing\",\"description\":\"specialized electronic circuit; graphics accelerator\",\"name\":\"Graphics processing unit\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Graphics_processing_unit\",\"https://www.wikidata.org/wiki/Q183484\",\"https://www.google.com/search?kgmid=/m/022l1f\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q188768\",\"@type\":\"Thing\",\"description\":\"measure of computer performance\",\"name\":\"Floating point operations per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Floating_point_operations_per_second\",\"https://www.wikidata.org/wiki/Q188768\",\"https://www.google.com/search?kgmid=/m/0l804\"]}],\"datePublished\":\"2027-01-02\",\"description\":\"How many GPU hours to train a 70B model? At 40% MFU, 1.4T tokens take about 413,000 H100 SXM GPU hours. That’s 16.8 days on 1,024 GPUs. Compare cluster sizes.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"The trainable fraction alone can’t predict GPU hours because every forward pass still uses the base weights. LoRA (arXiv:2106.09685) freezes those weights and trains low-rank adapters. Count tokens across all fine-tuning passes and measure tokens/s per GPU with your adapter setup, sequence length and GPU layout.\"},\"name\":\"Can I estimate LoRA GPU hours from the fraction of trainable weights?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Count only tokens you process after the checkpoint. Don't Stop Pretraining (arXiv:2004.10964) describes a second phase of pretraining on domain-specific text. Scaling Laws for Neural Language Models estimates work per token, so count each token twice if you make two passes.\"},\"name\":\"Do I count the original training tokens when I continue pretraining?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Recalculate throughput using NVIDIA’s H200 SXM specifications or its HGX B200 specifications and state your assumed MFU. NVIDIA’s H200 announcement gives 4.8 TB/s for HBM3e memory bandwidth, not compute throughput.\\nUsing PaLM’s MFU definition, divide training FLOPs by dense BF16 peak FLOP/s per GPU × MFU and convert seconds to hours.\"},\"name\":\"Can I reuse H100 throughput for H200 or B200 GPUs?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1383412\",\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q125522232\",\"@type\":\"Thing\",\"description\":\"large language model\",\"name\":\"Llama 3\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q125522232\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q127726799\",\"@type\":\"Thing\",\"description\":\"large language model\",\"name\":\"Llama 3.1\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q127726799\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q130145067\",\"@type\":\"Thing\",\"description\":\"fine-tuning technique for LLMs\",\"name\":\"LoRA\",\"sameAs\":[\"https://en.wikipedia.org/wiki/LoRA_(machine_learning)\",\"https://www.wikidata.org/wiki/Q130145067\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q54083815\",\"@type\":\"Thing\",\"description\":\"floating-point number format optimized for machine learning\",\"name\":\"Bfloat16 floating-point format\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Bfloat16_floating-point_format\",\"https://www.wikidata.org/wiki/Q54083815\",\"https://www.google.com/search?kgmid=/g/11g0kd29_l\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q125348558\",\"@type\":\"Thing\",\"description\":\"series of NVIDIA graphics cards with Hopper architecture for data centers, enterprises and research institutions\",\"name\":\"Nvidia H100\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q125348558\"]}],\"name\":\"How many GPU hours are needed to train a 70B model?\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/z2kLjkaH3lF8mCsJWFb-bnXVeITINFDQ.webp\"},\"url\":\"https://cogore.com/blog/gpu-hours-seventy-billion-model\"},{\"@id\":\"https://cogore.com/blog/gpu-hours-seventy-billion-model#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q183484\"},{\"@id\":\"https://www.wikidata.org/wiki/Q188768\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Scaling Laws for Neural Language Models\",\"url\":\"https://arxiv.org/pdf/2001.08361\"},{\"@type\":\"CreativeWork\",\"name\":\"LoRA: Low-Rank Adaptation of Large Language Models\",\"url\":\"https://arxiv.org/pdf/2106.09685\"},{\"@type\":\"CreativeWork\",\"name\":\"NVIDIA H100 Tensor Core GPU\",\"url\":\"https://www.nvidia.com/en-us/data-center/h100/\"},{\"@type\":\"CreativeWork\",\"name\":\"PaLM: Scaling Language Modeling with Pathways\",\"url\":\"https://arxiv.org/pdf/2204.02311\"},{\"@type\":\"CreativeWork\",\"name\":\"Training Compute-Optimal Large Language Models\",\"url\":\"https://arxiv.org/pdf/2203.15556\"},{\"@type\":\"CreativeWork\",\"name\":\"Meta Llama 3 70B Model Card, Training Data\",\"url\":\"https://huggingface.co/meta-llama/Meta-Llama-3-70B#training-data\"},{\"@type\":\"CreativeWork\",\"name\":\"Meta Llama 3 70B Model Card, Carbon Footprint\",\"url\":\"https://huggingface.co/meta-llama/Meta-Llama-3-70B\"},{\"@type\":\"CreativeWork\",\"name\":\"Llama 3.1 70B Model Card, Model Information\",\"url\":\"https://huggingface.co/meta-llama/Llama-3.1-70B\"},{\"@type\":\"CreativeWork\",\"name\":\"Training Compute-Optimal Large Language Models\",\"url\":\"https://cogore.com/tools/scaling-law-calculator\"},{\"@type\":\"CreativeWork\",\"name\":\"The Llama 3 Herd of Models\",\"url\":\"https://arxiv.org/pdf/2407.21783\"},{\"@type\":\"CreativeWork\",\"name\":\"Checkpoint interval calculator\",\"url\":\"https://cogore.com/tools/checkpoint-interval-calculator\"},{\"@type\":\"CreativeWork\",\"name\":\"Cogore interactive labs\",\"url\":\"https://cogore.com/labs\"},{\"@type\":\"CreativeWork\",\"name\":\"ZeRO training memory calculator\",\"url\":\"https://cogore.com/tools/training-memory-calculator\"},{\"@type\":\"CreativeWork\",\"name\":\"ZeRO: Memory Optimizations Toward Training Trillion Parameter Models\",\"url\":\"https://arxiv.org/pdf/1910.02054\"},{\"@type\":\"CreativeWork\",\"name\":\"NVIDIA Supercharges Hopper, the World’s Leading AI Computing Platform\",\"url\":\"https://nvidianews.nvidia.com/news/nvidia-supercharges-hopper-the-worlds-leading-ai-computing-platform\"},{\"@type\":\"CreativeWork\",\"name\":\"LoRA: Low-Rank Adaptation of Large Language Models\",\"url\":\"https://arxiv.org/abs/2106.09685\"},{\"@type\":\"CreativeWork\",\"name\":\"Don't Stop Pretraining: Adapt Language Models to Domains and Tasks\",\"url\":\"https://arxiv.org/abs/2004.10964\"},{\"@type\":\"CreativeWork\",\"name\":\"NVIDIA H200 Tensor Core GPU\",\"url\":\"https://www.nvidia.com/en-us/data-center/h200/\"}],\"dateModified\":\"2027-01-02\",\"datePublished\":\"2027-01-02\",\"description\":\"How many GPU hours to train a 70B model? At 40% MFU, 1.4T tokens take about 413,000 H100 SXM GPU hours. That’s 16.8 days on 1,024 GPUs. Compare cluster sizes.\",\"headline\":\"How many GPU hours are needed to train a 70B model?\",\"image\":\"https://api.birchseek.com/m/z2kLjkaH3lF8mCsJWFb-bnXVeITINFDQ.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/gpu-hours-seventy-billion-model#webpage\"},\"keywords\":[\"how many gpu hours to train a 70b model\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/gpu-hours-seventy-billion-model#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1383412\"},{\"@id\":\"https://www.wikidata.org/wiki/Q125522232\"},{\"@id\":\"https://www.wikidata.org/wiki/Q127726799\"},{\"@id\":\"https://www.wikidata.org/wiki/Q130145067\"},{\"@id\":\"https://www.wikidata.org/wiki/Q54083815\"},{\"@id\":\"https://www.wikidata.org/wiki/Q125348558\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1817},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"email\":\"contact@cogore.com\",\"image\":{\"@id\":\"https://cogore.com/#logo\"},\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]}],\"legalName\":\"Internet Technology Services LLC\",\"logo\":{\"@id\":\"https://cogore.com/#logo\",\"@type\":\"ImageObject\",\"contentUrl\":\"https://cogore.com/icons/chip-512.png\",\"url\":\"https://cogore.com/icons/chip-512.png\"},\"name\":\"Cogore\",\"sameAs\":[\"https://github.com/zhom/cogore\"],\"url\":\"https://cogore.com/\"}]}"
tags:
  - gpu hours
  - 70b models
  - llm pretraining
  - nvidia h100
  - model flops utilization
  - llama 3
title: How many GPU hours are needed to train a 70B model?
---

**Budget about 413,000 H100 SXM GPU hours for one pretraining run of a dense 70B language model on 1.4T tokens. To calculate how many GPU hours to train a 70B model, assume 40% [model FLOPs utilization](https://arxiv.org/pdf/2204.02311) (MFU) and a dense BF16 peak of 989 TFLOP/s. The [6ND formula from Scaling Laws](https://arxiv.org/pdf/2001.08361) gives `6×70×10⁹×1.4×10¹² ÷ (989×10¹²×0.40×3,600)`.**

[NVIDIA’s H100 SXM specifications](https://www.nvidia.com/en-us/data-center/h100/) mark the higher BF16 Tensor Core rating of 1,979 TFLOP/s with an asterisk for sparsity.

For a 14-day reservation, count one GPU hour for each hour you hold one GPU. If the run won't fit, compare your options:

| Option | What to check before booking |
| --- | --- |
| Raise throughput per GPU | Can you sustain the target rate with your planned sequence length and checkpoint schedule? |
| Book more GPUs | Can the larger cluster maintain the per-GPU rate you used in the estimate? |

> **Key Takeaways**
> - GPU hours grow in proportion to processed tokens when model size and per-GPU throughput stay fixed.
> - [Meta’s Llama 3 70B figures](https://huggingface.co/meta-llama/Meta-Llama-3-70B) cover pretraining. Its [Llama 3.1 70B figures](https://huggingface.co/meta-llama/Llama-3.1-70B) cover cumulative training.
> - Don't add checkpoint pauses or recovery time if your throughput measurement already includes them.
>
> **Deadline check:** Processing 1.4T tokens in 14 days on 1,024 H100 SXMs requires about 48% MFU across the full reservation.

## How many GPU hours to train a 70B model from scratch?

For dense 70B pretraining, divide the [6ND estimate of training FLOPs](https://arxiv.org/pdf/2001.08361) by sustained FLOP/s per GPU, then by 3,600 seconds per hour.

*Scaling Laws for Neural Language Models* estimates about `2N` floating-point operations (FLOPs) per token for the forward pass and `4N` for the backward pass. For this run, assume `N ≈ 70B` non-embedding parameters and `D = 1.4T` processed tokens.

[The PaLM paper](https://arxiv.org/pdf/2204.02311) defines MFU as achieved model FLOP/s divided by peak hardware FLOP/s. Count the operations the model requires for the forward and backward passes. Exclude extra work to recompute activations.

Omit context-dependent attention only when its cost is small compared with `6N`. For longer contexts, include the required attention operations in both the training FLOPs and the numerator of PaLM’s MFU ratio.

Check the estimate for [NVIDIA’s H100 SXM](https://www.nvidia.com/en-us/data-center/h100/) with the [training cost and time calculator](https://cogore.com/tools/llm-training-cost-calculator).

```text
6N = 420 × 10^9 FLOPs/token
6ND = 6 × 70 × 10^9 × 1.4 × 10^12 = 5.88 × 10^23 FLOPs
1 TFLOP = 10^12 FLOPs
Sustained = 989 × 0.40 = 395.6 TFLOP/s per GPU
          = 395.6 × 10^12 FLOP/s per GPU
5.88 × 10^23 FLOPs ÷ (395.6 × 10^12 FLOP/s per GPU)
≈ 1.48635 × 10^9 GPU seconds
1.48635 × 10^9 GPU seconds ÷ 3,600 s/h ≈ 412,875 GPU hours
```

NVIDIA’s dense BF16 peak gives a ceiling of `989 × 10^12 ÷ (6 × 70 × 10^9) ≈ 2,355 tokens/s per GPU`.

Divide measured cluster tokens/s by the GPU count before comparing rates. If the per-GPU result exceeds the ceiling, check precision, sparsity and FLOPs per token.

## How many GPU hours to train a 70B model on 1T versus 15T tokens?

Following [PaLM’s MFU definition](https://arxiv.org/pdf/2204.02311), assume 40% for all three runs.

| Processed tokens | Calculated training FLOPs | Calculated H100 SXM GPU hours |
| --- | --- | --- |
| 1T | `4.2 × 10^23` | ≈295,000 |
| 1.4T | `5.88 × 10^23` | ≈413,000 |
| 15T | `6.3 × 10^24` | ≈4.42 million |

Chinchilla’s authors chose model size and token count together to minimize loss at fixed compute. Their 70B model processed 1.4T tokens, or `1.4 × 10^12 ÷ (70 × 10^9) = 20` tokens per parameter.

Use the [scaling law calculator](https://cogore.com/tools/scaling-law-calculator) to choose a different split between parameters and tokens under the same compute budget.

Meta reports “over 15 trillion tokens” for [Llama 3 70B pretraining](https://huggingface.co/meta-llama/Meta-Llama-3-70B#training-data). Its [carbon footprint table](https://huggingface.co/meta-llama/Meta-Llama-3-70B) lists 7.7 million H100-80GB GPU hours for the family.

Meta’s [Llama 3.1 70B model card](https://huggingface.co/meta-llama/Llama-3.1-70B) lists “15T+” for pretraining in the model table and “~15 trillion tokens” under Training Data. The emissions table reports 39.3 million H100-80GB GPU hours of cumulative training across the family.

| Release and size | Token-count wording | Accelerator | Reported GPU hours | Reporting scope |
| --- | --- | --- | --- | --- |
| Llama 3 70B | Over 15T | H100-80GB | 6.4 million | Pretraining |
| Llama 3.1 70B | 15T+ (table), ~15T (overview) | H100-80GB | 7.0 million | Cumulative training |

To check a 1.4T token budget against Llama 3.1 70B, use 15T as a rounded reference. Holding per-GPU throughput constant gives `7.0 million GPU hours × 1.4 / 15 ≈ 653,000 GPU hours`.

Combining the rounded pretraining token count with Meta’s cumulative training hours implies `6 × 70 × 10^9 × 15 × 10^12 ÷ (7.0 × 10^6 × 3,600) ≈ 250 × 10^12 FLOP/s` per GPU.

## Which delays does measured training throughput include?

Measured training throughput includes communication delays, checkpoint pauses and restarts only if the timer runs through them.

Check the benchmark against the run you're planning:

- **Workload:** Match the model size, sequence length and precision.
- **Cluster:** Match the GPU count `G` and parallel layout.
- **Token counter:** Check whether it counts tokens processed again after a restart.
- **Timer:** Record when it starts, when it stops and which delays it excludes.

| Benchmark rate | How to get cluster throughput `R` |
| --- | --- |
| Average useful tokens/s per GPU | Multiply the reported rate by `G`. |
| Useful tokens/s across the cluster | Use the reported rate. Don’t multiply by `G` again. |

Divide the processed token count by `R` to get elapsed seconds. Multiply by `G` and convert seconds to hours:

```text
GPU hours = processed tokens × G ÷ (R × 3,600 s/h)
```

The formula requires a token rate, so don’t substitute per-GPU TFLOP/s for `R`.

Under [PaLM’s definition of model work](https://arxiv.org/pdf/2204.02311), the 70B estimate assumes 40% MFU during active steps, or `0.40 × peak tokens/s`. Step time includes communication, synchronization and activation recomputation.

In [The Llama 3 Herd of Models](https://arxiv.org/pdf/2407.21783), Meta reports 466 interruptions over 54 days of 405B pretraining: 47 planned and 419 unexpected. Use your cluster’s own logs to estimate downtime for 70B pretraining.

The active-step estimate excludes checkpoint pauses, restarts and replay. If you’re using measured throughput, check how the timer handles each pause:

- **Pause included:** Don’t add those GPU hours again.
- **Pause excluded:** Add `pause hours × GPUs held during the pause`. For a half-hour restart on 512 GPUs, that’s `0.5 h × 512 GPUs = 256 GPU hours`.

Add replayed tokens to the processed count only if `R` excludes replay time. Use the [checkpoint interval calculator](https://cogore.com/tools/checkpoint-interval-calculator) to weigh time spent saving against work repeated after recovery.

## Can 1,024 H100s finish pretraining in 14 days?

At an assumed 40% MFU, 1,024 [NVIDIA H100 SXMs](https://www.nvidia.com/en-us/data-center/h100/) miss the 14-day deadline for 1.4T tokens: `412,875 ÷ 1,024 ÷ 24 ≈ 16.8 days`.

### How many GPU hours to train a 70B model at lower utilization?

Keep the assumed dense BF16 peak at 989 TFLOP/s per GPU for this comparison.

| GPU count | Assumed MFU | Required GPU hours | Elapsed days |
| --- | --- | --- | --- |
| 512 | 40% | 412,875 | 33.6 |
| 1,024 | 40% | 412,875 | 16.8 |
| 1,024 | 30% | 550,500 | 22.4 |

If each GPU maintains its token rate, doubling the GPU count doubles cluster throughput and halves elapsed time. Total GPU hours stay constant.

Meta describes its parallel layout in [The Llama 3 Herd of Models](https://arxiv.org/pdf/2407.21783). When you benchmark a larger cluster, check how much step time the GPUs spend waiting for transfers.

If MFU falls to 30% on 1,024 GPUs, [PaLM’s throughput ratio](https://arxiv.org/pdf/2204.02311) gives `412,875 × 0.40 ÷ 0.30 = 550,500 GPU hours`.

[Try the interactive labs](https://cogore.com/labs) at Cogore. In *Fit a run into 14 days*, vary the schedule assumptions for the simulated training run.

Your reservation supplies `1,024 GPUs × 14 days × 24 h/day = 344,064 GPU hours`. Required MFU across that window is `0.40 × 412,875 ÷ 344,064 ≈ 48%`. Any downtime raises the MFU you need during active steps.

At 40% MFU, round `412,875 ÷ (14 × 24 × 8)` up to a whole eight-GPU node.

Check weights, gradients and optimizer state with the [training memory calculator](https://cogore.com/tools/training-memory-calculator). Leave room for activations too, as [the ZeRO paper](https://arxiv.org/pdf/1910.02054) explains. Once everything fits, benchmark the layout against the required MFU.

## Frequently asked questions

Fine-tuning starts from a checkpoint, as [the LoRA paper](https://arxiv.org/pdf/2106.09685) describes, so estimate its GPU hours separately from pretraining.

### Can I estimate LoRA GPU hours from the fraction of trainable weights?

The trainable fraction alone can’t predict GPU hours because every forward pass still uses the base weights. [LoRA (arXiv:2106.09685)](https://arxiv.org/abs/2106.09685) freezes those weights and trains low-rank adapters. Count tokens across all fine-tuning passes and measure tokens/s per GPU with your adapter setup, sequence length and GPU layout.

### Do I count the original training tokens when I continue pretraining?

Count only tokens you process after the checkpoint. [Don't Stop Pretraining (arXiv:2004.10964)](https://arxiv.org/abs/2004.10964) describes a second phase of pretraining on domain-specific text. [Scaling Laws for Neural Language Models](https://arxiv.org/pdf/2001.08361) estimates work per token, so count each token twice if you make two passes.

### Can I reuse H100 throughput for H200 or B200 GPUs?

Recalculate throughput using [NVIDIA’s H200 SXM specifications](https://www.nvidia.com/en-us/data-center/h200/) or its HGX B200 specifications and state your assumed MFU. [NVIDIA’s H200 announcement](https://nvidianews.nvidia.com/news/nvidia-supercharges-hopper-the-worlds-leading-ai-computing-platform) gives 4.8 TB/s for HBM3e memory bandwidth, not compute throughput.

Using [PaLM’s MFU definition](https://arxiv.org/pdf/2204.02311), divide training FLOPs by `dense BF16 peak FLOP/s per GPU × MFU` and convert seconds to hours.

## Set a GPU budget for your pretraining deadline

To process 1.4T tokens in 14 days, set a cluster target of `1.4 × 10¹² ÷ (14 × 24 × 3,600) ≈ 1.16 million useful tokens/s` across the full reservation.

Check the planned GPU count against that token target. To estimate how many GPU hours to train a 70B model, use [6N](https://arxiv.org/pdf/2001.08361) FLOPs/token for dense training. Assume a BF16 peak of 989 TFLOP/s per [H100 SXM](https://www.nvidia.com/en-us/data-center/h100/).

For 1,024 GPUs, [PaLM’s throughput ratio](https://arxiv.org/pdf/2204.02311) gives `1,157,407 ÷ (1,024 × 2,355) ≈ 48%` required MFU. At 40% MFU, request at least `⌈1,024×0.48÷(8×0.40)⌉ = 154` eight-GPU nodes before allowing for additional downtime.

Send your infrastructure team a reservation checklist:

- **Training workload:** Specify the processed token count and precision.
- **Cluster layout:** List the GPU count and parallel layout.
- **Throughput:** Give the expected cluster rate in useful tokens/s. State whether it includes checkpoint pauses and recovery.
- **Rental budget:** Calculate `billable GPU hours × documented rate per GPU hour`.
- **Experiments:** Budget these separately so they don’t consume the planned training allocation.

[Start the pretraining path](https://cogore.com/paths/pretraining).

## Sources

[Scaling Laws for Neural Language Models](https://arxiv.org/pdf/2001.08361) · [NVIDIA H100 Tensor Core GPU](https://www.nvidia.com/en-us/data-center/h100/) · [Meta Llama 3 70B Model Card, Carbon Footprint](https://huggingface.co/meta-llama/Meta-Llama-3-70B) · [Llama 3.1 70B Model Card, Model Information](https://huggingface.co/meta-llama/Llama-3.1-70B) · [PaLM: Scaling Language Modeling with Pathways](https://arxiv.org/pdf/2204.02311) · [Training Compute-Optimal Large Language Models](https://arxiv.org/pdf/2203.15556) · [The Llama 3 Herd of Models](https://arxiv.org/pdf/2407.21783) · [Cogore interactive labs](https://cogore.com/labs). Every other source is linked where the article cites it.

Facts checked on 31 December 2026 against 18 sources.
