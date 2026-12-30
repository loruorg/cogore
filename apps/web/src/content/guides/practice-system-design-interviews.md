---
title: "How to practice system design for interviews"
metaTitle: "How to practice system design for interviews"
description: "A practice plan for system design interviews in Cogore: the core path, estimates, multi-stage challenges, timed sandbox drills and practice with a partner."
order: 1
published: 2026-10-30
updated: 2026-12-30
related: [back-of-the-envelope-estimation, load-test-a-system-design, find-the-bottleneck]
cta:
  text: "Start with level 1 of the core path. It takes a few minutes and needs no account."
  label: "Play the first level"
  href: /play/signal-01
---

In a system design interview, you may get a brief product description and have to estimate traffic, design a system and explain your choices. Use the Cogore simulator to change the load and see when your design fails and why.

This plan takes about four weeks at three or four short sessions a week. Use a browser for steps 1 to 5 without an account. For step 7, sign in to use a room or share your screen as a guest.

> Note: The board simulator checks your design. It does not interview you or grade what you say. Explain your choices out loud as you play and practice with a partner (step 7).

## 1. Play the core path in order

Open the [level map](/map). The core path has 41 levels in 8 chapters:

| Chapter | Topics |
|---|---|
| 1. One machine | The bottleneck, the latency ladder, the size of a box |
| 2. Caching | Hit ratio, stale reads, stampedes, the edge |
| 3. Many machines | Load balancers, state outside the process |
| 4. Queues | Async work, requests in flight, backpressure, duplicates |
| 5. Failure | Timeouts, retries, nines, failure domains |
| 6. Copies | Replicas, lag, quorums, network cuts |
| 7. Partitions | Shard keys, hot keys, adding nodes, tail latency |
| 8. Planet scale | Light in glass, long paths, three continents |

Each chapter ends with a boss level, and each chapter opens more depth worlds on the map. Play one chapter per session. Before you select **Run**, say what you expect to fail and why. After the run, compare your guess with the first line of the report timeline.

Find the part that limits the system and fix only that part. [How to find the bottleneck in a system design](/guides/find-the-bottleneck) shows the method.

## 2. Learn the numbers you will use

Interviewers expect quick estimates: requests per second, servers, storage, bandwidth. Learn the method in [How to do back-of-the-envelope estimates](/guides/back-of-the-envelope-estimation), then play the Estimate levels, such as [How many boxes?](/l/signal-05), [Requests in flight](/l/signal-09) and [A year of writes](/l/signal-14).

Keep the [latency, throughput and prices](/numbers) page open while you practice. Learn the order of magnitude of each step on the latency ladder, from a memory read to a round trip between continents.

## 3. Solve challenges as full prompts

Open [Challenges](/challenges) and adapt one design as each stage adds traffic or limits. A final hidden test runs your last board again with a new traffic seed.

![The URL shortener challenge with its four stages and the final test.](/guides/url-shortener-challenge.webp)

Good first challenges for common interview prompts:

| Challenge | What it practices |
|---|---|
| [URL shortener](/c/url-shortener) | IDs that never collide, a cache for 100 reads per write, click counts off the hot path |
| [Rate limiter service](/c/rate-limiter) | A token bucket, one count for many limiters, a limit per region, a limiter that fails |
| [Notification service](/c/notifications) | Provider limits, user preferences, retries and duplicates |
| [Search box: typeahead](/c/typeahead) | A prefix index, answers from memory, an edge cache, trends every minute |
| [Online shop: flash sale](/c/shop-flash-sale) | Stock under load, one hot product, durable reservations, idempotent orders |
| [Work queue](/c/work-queue) | One owner per job, finish once, retries, expired and failed work |

Before stage 1, give yourself five minutes. Write the requirements, the scale and the targets on paper, as you would in an interview. Then play the stages and check which of your guesses held.

## 4. Run timed drills in the sandbox

The [sandbox](/sandbox) has every part and lets you set your own traffic and targets. Use it for prompts that are not in the game. A 45-minute drill:

1. Five minutes: write the functional requirements and the scale. Turn the scale into numbers: requests per second at peak, read share, response size.
2. Five minutes: open **Test settings**. Set the traffic and add targets, for example p99 latency at most 200 ms and Error rate at most 0.01.
3. Twenty minutes: build the design and select **Run test**. Explain each part out loud as you add it.
4. Ten minutes: break it. Add a spike to the traffic or change the seed, and run again. Say which part fails first and what you would change.
5. Five minutes: read the **Monthly invoice** in the results and name the most expensive part.

[How to load test a system design in your browser](/guides/load-test-a-system-design) and [How to simulate a traffic spike](/guides/simulate-a-traffic-spike) cover the settings.

## 5. Explain trade-offs

Explain which option you would choose and why. The [concept pages](/learn) give a short definition and two boards for each idea. The comparison pages give both sides of one choice with measured results, for example:

- [Cache-aside or write-through](/vs/cache-aside-vs-write-through)
- [Sync or async replication](/vs/sync-replication-vs-async-replication)
- [Fan-out on read or on write](/vs/fan-out-on-read-vs-fan-out-on-write)
- [Work queue or log](/vs/work-queue-vs-log)

Pick one comparison a day. Say the trade-off in two sentences without notes, then read the page and check what you missed.

## 6. Keep a daily habit

The [Daily](/daily) gives one new board each UTC day. It is a good warm-up before an interview day. Your first verified pass of the day ranks on the daily leaderboard if you are signed in. Later runs are practice. Past boards stay playable under **Past boards**.

## 7. Practice with a partner

Practice with a partner at least once a week.

- Open [Start a room](/room), give the room a name, and select **Start room**. Then select **Invite** and **Make link**. An invite lets the other person **Edit the board** or **Only watch**, and anyone with the link can join for 7 days. Rooms need an account.
- One person reads a prompt and asks questions. The other person builds and explains. Run the test together and talk about the first failure.

Without an account, share the screen in a call and work in the sandbox.

## Troubleshooting

| Problem | What to do |
|---|---|
| A core level shows as locked | Pass the level before it. Each chapter opens in order. |
| You pass levels by trial and error | Before each run, write the part that you expect to fail. Compare after the run. |
| The final test fails after every stage passed | The last board has no headroom for a new traffic seed. Lower the load on the busiest part. |
| "Rooms need an account." | Sign in from **Account**, or practice over a shared screen. |
| "Sign in to rank your first pass." | The Daily ranks only signed-in players. Guests can still play it. |
