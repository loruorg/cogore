---
title: "How to teach a class with Cogore"
metaTitle: "Teach system design and LLMs with free labs"
description: "Use free lessons, labs and system design boards in a class. Students need no account. Embed a lab in your course page and give a board as homework."
order: 16
published: 2026-12-30
updated: 2026-12-30
related: [embed-a-system-design, system-design-workshop, play-offline]
cta:
  text: "Pick a lab for the next class and open it on the projector."
  label: "See all labs"
  href: /labs
---

Cogore works for a university course, a bootcamp or a study group. Students open a page in a browser on a phone or a laptop. They need no account and pay nothing, and there are no ads.

## 1. Choose the material

| You teach | Start with |
|---|---|
| Machine learning | The [ML foundations and network lessons](/lessons), with the labs on [backpropagation](/labs/backward-pass) and [optimizers](/labs/optimizer-race) |
| Language models | The [pretraining path](/paths/pretraining), with the labs on [attention](/labs/attention-microscope) and [tokenizers](/labs/bpe-merges) |
| Distributed systems | The [level map](/map), one chapter in each class |
| Databases and storage | The [comparison pages](/vs), such as [B-tree or LSM tree](/vs/b-tree-vs-lsm-tree) |

A lesson has worked examples, a quiz and review cards. A lab shows one idea that students can move. A level is a small system that fails until they repair it.

## 2. Show a lab in class

Open a lab on the projector and ask the class to predict the result before you change an input. Each lab states a goal and marks it when you reach it. The settings stay in the address, so you can prepare a state at home and open the link in class.

![The ring all-reduce lab: four ranks pass a buffer of 64 KiB around a ring, and a curve compares the ring with a tree.](/guides/ring-all-reduce-lab.webp)

## 3. Put a lab in your course page

Select **Share** on a lab, then **Embed**. Paste the code into any page that allows an `iframe`:

```html
<iframe
  src="https://cogore.com/embed/labs/ring-all-reduce"
  title="Ring all-reduce"
  width="100%"
  height="760"
  loading="lazy"
  style="border: 0"
></iframe>
```

[How to embed a lab](/guides/embed-a-lab) has the steps for WordPress. To show a system design board, use [a public share](/guides/embed-a-system-design).

## 4. Give homework

Give the link of a level, for example [How many boxes?](/l/signal-05). The simulator gives the same result for the same design, so two students with the same board get the same latency and cost. Ask for a screenshot of the report and two sentences on what failed first and why.

For a class with no network, students can save a path on their device before. See [How to play offline](/guides/play-offline).

## 5. Change the content

The lessons, the levels and the code are open source under the MIT license. You can run your own copy, change a lesson or [send a correction](/open-source).
