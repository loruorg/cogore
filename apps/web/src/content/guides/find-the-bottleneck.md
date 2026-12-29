---
title: "How to find the bottleneck in a system design"
metaTitle: "How to find the bottleneck in a system design"
description: "Compare demand with capacity, read the first failure in the report, replay the moment it broke, and fix the part that limits your design in Cogore."
order: 5
published: 2026-10-30
updated: 2026-10-30
related: [load-test-a-system-design, simulate-a-traffic-spike, get-three-stars]
cta:
  text: "The first level is a database that gets twice the reads it can answer. Find its bottleneck in under a minute."
  label: "Play the first level"
  href: /play/signal-01
---

A bottleneck is the part that reaches its limit first. When it is full, requests wait in its queue, latency grows, and then requests fail. Everything behind it gets less work, so it can look healthy.

Cogore shows the load of each part during a run and lists what broke first after the test. This method works the same in a level and in the [sandbox](/sandbox). You need a board that fails a target, or a board that you think is close to its limit.

## 1. Compare demand with capacity before you run

In a Build, Fix, Tune or Survive level, check these three lines on the mission card.

| Line | What it shows |
|---|---|
| Traffic | The request rate, and the share of reads when it matters |
| Limit | The part that limits the start board, in the form "Postgres answers about 1,000 reads/s" |
| Bill | What the board costs each month, against the budget |

The first level, [Overloaded database](/l/signal-01), sends 2,000 requests per second to a database that answers about 1,000 reads per second. Demand is twice the capacity, so the database is the bottleneck before you run anything.

For each part, divide the rate that reaches it by the rate that it can serve. A part above 1.0 fails. A part above 0.8 has little room for a spike. The [throughput table](/numbers) lists how many requests one vCPU of each part serves in the simulator, for example 15,000 SQL reads or 2,500 SQL writes per second.

## 2. Run the test and read the first failure

In a level, select **Run**. In the sandbox, select **Run test**.

If a goal fails, the report opens with one line such as "Failed at 0:04. p99 latency 1.2 s. Target 200 ms." The time is when the first target broke. Under **Timeline**, the report lists the causes in time order, for example:

- "Postgres CPU at 100 percent."
- "Postgres queue at 3,100 requests."
- "API server pool is full: 64 requests for 64 slots."

Start with the first line to find the likely cause. Later entries often show the effects of the bottleneck, such as a full queue upstream, timeouts or client errors.

In the sandbox, the same list is under **First failures** in the results, with the time, the part and the measured value.

## 3. Replay the moment it broke

Select a line in the timeline. The board moves to that moment of the run and selects the part. You can also select **Replay** in the report, or move the **Replay time** slider in the sandbox results.

On the board, look at three signals:

| Signal | What it tells you |
|---|---|
| The load bar under a part | Gray when there is room. It turns to the warning color at 80 percent and to the hot color at 100 percent. |
| The rate on a part | A database shows "used / capacity", such as `1,900 / 1,000 reads/s`. A cache shows its rate and its hit share. |
| The part outline | It glows hot as the load passes 80 percent. |

The bottleneck is the part that reaches 100 percent first. To see it happen, select **Watch run** in the level menu (**Watch live** in the sandbox) and slow the speed down.

## 4. Match the cause to a fix

Match the message in the timeline to a change in the part settings.

| Cause in the report | Usual fix |
|---|---|
| CPU at 100 percent | Take work off the part (a cache, a queue), add **Replicas** behind a load balancer, or raise **vCPU**. |
| Queue at N requests | The consumers are too slow. Add workers or raise **Consumers**, or slow the producer down. |
| Pool is full | Raise **Worker pool**, or make each request faster so slots free up. |
| Drops connections | Put a **Connection pooler** between the services and the database. |
| Network at N Mbps of M Mbps | Send less data, put static files on a CDN, or move the part to a bigger network link. |
| Hot key | One key gets most reads. Keep copies of the hot key, or cache it closer to the caller. |
| Reads N times more rows than an indexed read | Add an **Index** to the table. |
| Disk at N IOPS | Cache reads, batch writes, or move the data to a faster disk. |

If the level does not allow a part or setting, try another fix. Each level has three hints. Select **Hint** in a failed report to see the next one.

## 5. Fix one thing and run again

Change one part or one setting and run the test again. Once you fix the first bottleneck, another part may reach its limit. Change it only if it prevents you from meeting a target.

Stop when every goal is met. In the level, extra parts add to the bill, and a cheaper design earns more stars. [How to get three stars on a Cogore level](/guides/get-three-stars) explains the rules.

## 6. Test the headroom

A design at 95 percent load passes a flat test and fails the first spike. Before you call it done:

- In the sandbox, change the **Seed** and run again. Random arrivals change, and a design with no room fails on some seeds.
- Add a spike to the traffic and run again. [How to simulate a traffic spike](/guides/simulate-a-traffic-spike) shows the curves.
- Check the load bars at the peak. A part that stays in the warning color is your next bottleneck.

## Troubleshooting

| Symptom | What to check |
|---|---|
| The report lists "Budget" or "Too many parts" | A level limit failed. Remove a part or pick a cheaper one. |
| "Fixed parts changed" in the report | The level locks some parts. Set them back, or select **Start over** in the level menu. |
| No part is hot, but p99 fails | Look at the traces. Distance and the number of calls in a chain add latency without load. |
| The error rate fails, latency passes | Look for a timeout or a rate limit that rejects requests fast. |
| The fix passes once and fails on another seed | The part is close to 100 percent. Give it room, for example one more replica. |

For background, the [capacity](/learn/capacity), [utilization and wait](/learn/utilization-and-wait) and [RED and USE methods](/learn/red-and-use-methods) pages explain the measurements behind these steps.
