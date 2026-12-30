---
title: "Pretraining run plan template"
metaTitle: "LLM pretraining run plan template"
description: "A free plan template for an LLM pretraining run: budget, model, data, speed, checkpoints, alarms and a go or no-go list. Copy it or download Markdown."
order: 14
published: 2026-12-30
updated: 2026-12-30
related: [postmortem-template, prepare-for-an-ai-lab-interview, back-of-the-envelope-estimation]
cta:
  text: "Test your plan on a simulated cluster: 14 days on call for 1,024 GPUs, in three minutes."
  label: "Keep the run alive"
  href: /run
---

A pretraining run spends most of its budget in one job, so write the plan before the reservation starts. This template covers the money, the model, the speed and the point at which you stop.

![The run game: 1,016 active GPUs, the loss without faults over 14 days, and the choices for checkpoint interval, spare nodes and peak learning rate.](/guides/keep-the-run-alive.webp)

[Download the template as Markdown](/templates/pretraining-run-plan.md). The same text is below.

```markdown
# Run plan: <model name>

Owner:            Run ID:            Date of the decision:

## Question

- What this run must show:
- The result that makes us stop:
- Quality needed: loss of at most <nats> on <fixed evaluation set>

## Budget

| Part | GPU hours | USD |
|---|---|---|
| Trials and proxies | | |
| Main run | | |
| Evaluation | | |
| Reserve for failures | | |
| Total | | |

- Price of a GPU hour:
- Storage, data preparation and staff time:

## Model and data

| Item | Value | Why |
|---|---|---|
| Parameters | | |
| Layers, width, heads | | |
| Context | | |
| Vocabulary and tokenizer version | | |
| Training tokens | | |
| Data mixture (source, share, passes) | | |
| Largest model that serving can hold | | |

## Speed

- Measured FLOP/s of one GPU, from a pilot with checkpoints on:
- Goodput expected:
- Days = 6 x parameters x tokens / (GPUs x real FLOP/s x goodput x 86,400) =
- Calendar: start, end, and the reservation that covers it:

## Training settings

- Optimizer, peak learning rate, warmup, decay:
- Batch and gradient accumulation:
- Precision and parallel layout:
- Memory of one GPU: state, activations, reserve:

## Checkpoints

- Time of one save:
- Failures of the cluster, one every <hours>:
- Interval = sqrt(2 x save time x time between failures) =
- Last restore test (date, time it took):

## Alarms

| Signal | Healthy | Act when | Action | Who |
|---|---|---|---|---|
| Loss | | | | |
| Gradient norm before clipping | | | | |
| Time of one step | | | | |
| Retained tokens per second | | | | |
| Time since the last good checkpoint | | | | |

## Go or no go

- [ ] The pilot resumed from a checkpoint with the same loss
- [ ] The data order repeats after a restart
- [ ] The evaluation set is not in the training data
- [ ] Every alarm fired once in a test
- [ ] Two people can stop the run

Decision and reason:
```

## 1. Split the budget first

Do not give all GPU hours to the main run. An example with 12,000 GPU hours at 2.50 USD each: 1,200 for trials, 600 for evaluation and 600 as a reserve. The main run gets 9,600. The [training cost calculator](/tools/llm-training-cost-calculator) gives the hours for a model and a number of tokens.

## 2. Remove choices that cannot work

Check the model against the two limits outside training. The data team can supply a fixed number of distinct tokens, and the serving team has a fixed memory for the weights. A model that breaks one of them drops out before you compare the quality.

## 3. Measure the speed

Use the FLOP/s of a pilot on the real shapes, with checkpoints on. A pilot that never saves cannot measure the time that saves take. If the pilot already reports useful tokens over the whole reservation, do not multiply by goodput again.

## 4. Set the checkpoint interval

Take the square root of 2 × save time × time between failures. With a save of 2 minutes and a failure every 39 hours, save about every 97 minutes. The [checkpoint calculator](/tools/checkpoint-interval-calculator) also shows the goodput.

## 5. Tie each alarm to an action

An alarm with no action wakes someone up for nothing. Write the healthy range of each signal in each phase. A 45-second save is normal, so an alarm on every gap of 10 seconds rings at each save. The lesson [Operate a run](/lessons/operate-a-run) has more examples.
