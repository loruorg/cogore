---
title: "How to prepare for an AI lab interview"
metaTitle: "How to prepare for an AI lab interview"
description: "A free study plan for research engineer and ML engineer interviews: find the weak round, study with a skip test, then practice code, design and debugging."
order: 18
published: 2026-12-30
updated: 2026-12-30
related: [practice-system-design-interviews, system-design-interview-template, pretraining-run-plan-template]
cta:
  text: "Answer mixed questions to find the lessons that you can skip."
  label: "Choose a path"
  href: /paths
---

Interviews for research engineers and ML engineers test several skills in one day: code, model math, systems design and debugging. This plan finds your weak round first, because that is where an hour of study helps most.

## 1. Ask for the list of rounds

The mix differs by lab, team and year. Ask the recruiter for the rounds, their length, the language and the tools that you may use. The lesson [How lab interviews work](/lessons/how-lab-interviews-work) lists common rounds and what each one measures.

## 2. Find the weak round

Give yourself a pass probability for each round. Assume that you must pass all of them. If four rounds are at 0.8 and one is at 0.4, your chance is 0.16. Move the weak one to 0.7 and it is 0.29. Move a strong one from 0.8 to 0.95 and it is only 0.19.

## 3. Study with a path

Pick the role: [Research Engineer](/paths/research-engineer), [Pretraining Engineer](/paths/pretraining), [Inference Engineer](/paths/inference), [RL Engineer](/paths/rl-engineer) or [ML Engineer](/paths/ml-engineer). Each path has a skip test. It asks mixed questions and removes the lessons that you can prove.

After a lesson, its cards go into [review](/review), which brings each one back at the time when you are about to forget it.

## 4. Do the numbers out loud

Design rounds need estimates without a calculator. Do ten [number drills](/drills) a day and say each step. Know these from memory:

- 6 FLOPs for each parameter and training token
- 2 GB for each billion parameters at 16 bits
- 86,400 seconds in a day
- 16 bytes of training state for each parameter with AdamW

The [calculators](/tools) check your result and show the arithmetic.

## 5. Write code against a check

The [workshops](/workshops) give you one Python file with tests. Start with [causal attention](/workshops/causal-attention), the [incremental KV cache](/workshops/incremental-kv-cache) and [scalar autograd](/workshops/scalar-autograd). Set a timer for 45 minutes and write without help.

## 6. Practice full cases with a clock

The [interview cases](/interview) have a prompt, the answers to your questions, a clock and a rubric. Do one of each kind:

| Kind | Case |
|---|---|
| Design | [Checkpoint storage for a large training run](/interview/checkpoint-storage-system) |
| Debugging | [One job in five hangs](/interview/one-job-in-five-hangs) |
| Estimation | [Ten estimates in twenty minutes](/interview/ten-estimates) |
| Research | [Judge a surprising result](/interview/surprising-result-two-weeks) |

Speak your answer aloud, then compare it with the marks of a strong and a weak answer. No plan can promise an offer, but you will know which round needs the next hour.
