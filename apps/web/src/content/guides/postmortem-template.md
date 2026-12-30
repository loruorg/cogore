---
title: "Postmortem template for services and training runs"
metaTitle: "Postmortem template for engineers"
description: "A free blameless postmortem template for a service or a training run: impact, work still owed, timeline, cause and actions that a test can check."
order: 15
published: 2026-12-30
updated: 2026-12-30
related: [pretraining-run-plan-template, simulate-a-traffic-spike, find-the-bottleneck]
cta:
  text: "Practice the live part first: read the signals of a failing cluster and choose the repair."
  label: "Keep the run alive"
  href: /run
---

A postmortem is finished when the same fault cannot do the same harm again. This template asks for the evidence and for a test of each action, and it has no field for who made a mistake.

[Download the template as Markdown](/templates/postmortem.md). The same text is below.

```markdown
# Postmortem: <what the user could not do>

Status:            Owner:            Reviewed on:

## Summary

- Start, detection, mitigation, end (one clock, with time zone):
- What users saw, how many, and for how long:
- What stopped the harm:

## Work still owed

| Item | Count | Oldest | Who clears it | By |
|---|---|---|---|---|
| Known to be pending | | | | |
| Outcome unknown | | | | |
| Done twice | | | | |

## Timeline

| Time | What happened | Who | Evidence (link) |
|---|---|---|---|
| | | | |

## Cause

- The state that people saw on their screens:
- The real state at the same moment:
- The step in the system that let the two differ:
- Why the test or the alarm did not show it:

## Actions

| Action | Effect that a test can check | Owner | Date | Result in production |
|---|---|---|---|---|
| Repair for today | | | | |
| Control that prevents a repeat | | | | |
| Alarm that finds it sooner | | | | |

## What worked

-
```

## 1. Count the work that is still owed

An incident does not end when the graphs look normal. A mailing service that restarts a job can send 60 notices twice, and a payment service can have transfers with an unknown result. List them, with the age of the oldest one and a person who clears them.

## 2. Ask what people saw

"The operator must check before a restart" is not a cause. Ask what the screen showed at that minute, and compare it with the real state. If the screen said 400 sent and the provider had accepted 460, the operator followed the procedure and the system gave a wrong picture. The action belongs to the system.

## 3. Write actions that a test can check

"Improve the monitoring" can never be finished. "A restart after a lost reply gives one accepted message for each notice" can be tested against the old release and the new one. Name one owner and a date, and keep the last column empty until someone checks the result in production.

Two lessons go deeper: [Lead a live incident](/lessons/lead-a-live-incident) and [Close an incident action](/lessons/close-an-incident-action).

## 4. For a training run

Use the same form. The harm is lost GPU hours or a damaged model, the work still owed is the tokens to train again, and the evidence is the last good checkpoint, the loss and the slowest rank.
