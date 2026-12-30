---
title: "System design interview template"
metaTitle: "System design interview template"
description: "A free system design template for a 45-minute interview: goals, estimates, API, the request path, trade-offs and failures. Copy it or download Markdown."
order: 13
published: 2026-12-30
updated: 2026-12-30
related: [practice-system-design-interviews, back-of-the-envelope-estimation, find-the-bottleneck]
cta:
  text: "Fill in the template for a URL shortener, then build it on the board and see if your numbers hold."
  label: "Open the URL shortener"
  href: /c/url-shortener
---

Use one page for the whole interview, so that the interviewer can follow your numbers and you cannot forget the failures. The template has six parts with a time for each, 45 minutes in total.

[Download the template as Markdown](/templates/system-design-interview.md). Paste it into a notes app, a wiki or a shared document. The same text is below.

```markdown
# System design: <name of the system>

## 1. Goal and limits (5 minutes)

- Users and what they do first:
- The one action that must work:
- Out of scope:
- Target: p99 latency of <ms> for <action>
- Target: error rate below <percent>
- Budget: <USD> a month
- Data that must never be lost:

## 2. Numbers (7 minutes)

| Quantity | Arithmetic | Result |
|---|---|---|
| Average requests/s | users x requests a day / 86,400 | |
| Peak requests/s | average x 3 | |
| Reads to writes | | |
| Bytes of one response | | |
| Peak traffic | peak requests/s x bytes x 8 | |
| New storage a day | writes a day x bytes x copies | |
| Servers | peak / (requests/s of one server x 0.6), plus 1 | |

The number that decides the design:

## 3. API and data (5 minutes)

- Calls (name, input, output):
- Main records and their keys:
- Queries that must be fast, with the index for each:

## 4. The whole path (8 minutes)

client -> <edge> -> <service> -> <store>

| Box | Its one job | State it owns | Load at peak | Capacity |
|---|---|---|---|---|
| | | | | |

The first box that fills up:

## 5. One or two parts in depth (12 minutes)

| Choice | Option A | Option B | Pick and reason |
|---|---|---|---|
| | | | |

## 6. Failure and change (8 minutes)

| Fault | What the user sees | What the system does |
|---|---|---|
| One server stops | | |
| The database primary stops | | |
| A dependency is slow | | |
| Traffic is 10 times the peak | | |

- How I see a fault (metric, limit, who gets the alarm):
- How I release a change and take it back:
- What I would cut first:
```

## 1. Goal and limits

Ask only questions whose answer changes the design. "Must the result arrive in 300 ms?" decides the caching and the region. "Which cloud do you use?" changes nothing that you draw today. If you get no answer, write down an assumption.

## 2. Numbers before boxes

The estimates show which part needs your time. Suppose a service has 2 million daily users with 30 reads each. That is about 700 reads per second on average and 2,100 at a peak of 3 times the average. One small server can answer that. If each read sends a photo of 400 KB, the peak is 6.7 Gbps, so the network is the problem and a CDN is the first box to discuss.

The [requests per second calculator](/tools/requests-per-second-calculator) writes out each step. Do it by hand first.

## 3. Draw the path once

Give each box one job, the state that it owns and its load at the peak. Compare the load with the capacity in the last column. The first box where the load is higher is your bottleneck, and it is the part to go into.

## 4. Choose with a reason

Write both options before you pick one. The [comparison pages](/vs) show the cost and the p99 of 60 such choices under the same load, for example [cache-aside or write-through](/vs/cache-aside-vs-write-through).

## 5. End with failures

Keep eight minutes for this part. Say what the user sees when one server stops, when the primary database stops and when a dependency is slow. An interviewer often asks for the 10 times case, so have an answer for which feature you turn off first.
