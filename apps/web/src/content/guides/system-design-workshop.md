---
title: "How to run a system design workshop for your team"
metaTitle: "Run a system design workshop for your team"
description: "A 90-minute system design workshop for an engineering team: one shared problem, written estimates, a board under load and a failure that you add live."
order: 17
published: 2026-12-30
updated: 2026-12-30
related: [teach-a-class-with-cogore, system-design-interview-template, simulate-a-traffic-spike]
cta:
  text: "Choose the problem for your first session."
  label: "See the challenges"
  href: /challenges
---

In this workshop a team designs one system, sees where it fails under load and repairs it. It takes 90 minutes, needs one laptop for each group and works with 4 to 20 people.

## 1. Pick one problem

Take a [challenge](/challenges) that is close to your own system. Each one has linked stages: traffic grows or a limit changes, and the board of one stage goes on to the next.

| Your team works on | Challenge |
|---|---|
| Payments | [Payment processing](/c/stripe-payments) |
| Messages and alerts | [Notification service](/c/notifications) |
| Search | [Search box: typeahead](/c/typeahead) |
| Jobs in the background | [Work queue](/c/work-queue) |
| AI features | [Coding agent](/c/coding-agent) |

Play it yourself before the session, so that you know which part fails first.

## 2. Estimate on paper (15 minutes)

Make groups of two to four people. Each group reads the brief of stage 1 and writes the peak load, the number of servers and the monthly cost. Use the [system design template](/guides/system-design-interview-template) or a blank page. No group opens the board yet.

Compare the numbers. When two groups differ by 10 times, let both explain. It is most often a wrong unit or the average in place of the peak.

## 3. Build and run (40 minutes)

Each group builds its design on the board and runs the test. The rule: before each run, one person says what will fail. The report shows the latency, the errors and the bill, so the group can check that prediction.

![The level Hit ratio: the cache reaches 79.3 percent and the goal is 90 percent, with the monthly bill beside it.](/guides/hit-ratio-level.webp)

Stop after 20 minutes and show the cheapest and the fastest design on the projector.

## 4. Break it (20 minutes)

Open the [sandbox](/sandbox) and add a fault: a traffic spike, a slow part or a stopped server. [How to simulate a traffic spike](/guides/simulate-a-traffic-spike) has the settings. Ask what a user sees in the first minute, and which alarm would ring.

## 5. Compare with your own system (15 minutes)

Ask each group for one answer to each question:

- Which part of our system has the same limit?
- What is its load at the peak, and its capacity?
- Which number do we not know?

The unknown numbers are the result of the workshop. Give each one an owner and a date.
