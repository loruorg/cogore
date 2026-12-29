---
title: "How to get three stars on a Cogore level"
metaTitle: "How to get three stars on a Cogore level"
description: "The exact star rules in Cogore: pass every goal, match the reference cost, then meet the third-star check. Plus the rules for estimates and hints."
order: 6
published: 2026-10-30
updated: 2026-10-30
related: [find-the-bottleneck, back-of-the-envelope-estimation, share-a-system-design]
cta:
  text: "Open the level map, pick a level with one or two stars, and select Improve it after your next pass."
  label: "Open the level map"
  href: /map
---

Each Cogore level gives up to three stars. One star means the design works. The other two mean it works at the cost and speed of a good design. The rules come from the simulator, and they are the same in every world.

Cogore saves stars on your device and syncs them to your account when you sign in. Sandbox tests do not give stars.

## 1. Know the three checks

The simulator measures the monthly cost, p99 latency and part count of a reference design for each level. These values set the par for your run.

| Stars | You need |
|---|---|
| 1 | Every goal is met and no level limit is broken, for the full test time. |
| 2 | One star, and a monthly cost at or below the cost of the reference design. |
| 3 | Two stars, and the third-star check of the level. |

Most levels set the third-star check to a p99 latency at or below the reference design's p99. Many others use the monthly cost. A few levels use their own metric and a fixed number, for example a completion time.

The report shows your stars, for example "Passed. 2 of 3 stars." It does not show the par values.

## 2. Pass first

Get one star before you cut anything. The mission card lists the goals, such as "p99 latency under 200 ms" and "Error rate under 0.1%", and the level limits, such as the budget and the part limit. After a run, each goal shows Met or Not met.

If the run fails, read the first line of the timeline in the report and fix that part. [How to find the bottleneck in a system design](/guides/find-the-bottleneck) shows the method.

## 3. Cut the cost for the second star

After a pass, select **Improve it**. The report closes and you can change the board again. Then lower the bill without losing a goal:

- Remove parts that carry little load. A part with a gray load bar at the peak has room to spare.
- Use a smaller size. Fewer vCPU, less memory or fewer replicas cost less.
- Put services on a host that you already pay for. In the dock, a part that says "On your VPS · no extra cost" adds nothing to the bill.
- Check each part against the problem in the level brief. Remove any part that adds cost without helping you meet a goal.

The **Bill** line on the mission card shows the cost against the budget while you edit. Run the test after each change. When the cost drops, the report shows a line such as "New best: cost 14 USD/mo, was 18 USD/mo."

## 4. Meet the third-star check

Most third stars ask for p99 latency at or below the reference design. To lower p99:

- Answer more reads from a cache, so fewer requests wait for the database.
- Remove a hop. Each call in a chain adds its own latency.
- Keep each part below about 80 percent load. Queues grow fast near 100 percent, and p99 grows with them.

Watch the cost while you do this. A third star needs the second star too, so a faster design that costs more than the reference design ends at one star.

If the third star still does not come, the check may be the cost or a level metric. Try the cheapest board that passes, then the fastest one at that cost.

## 5. Use the player results as a guide

After a pass, the report can show **How other players did** with charts for monthly cost, p99 latency and parts, and a line such as "Monthly cost: you 14 USD/mo. Better than 72 percent of players." The level page, for example [Overloaded database](/l/signal-01), shows the same charts under **How players did**. These charts need a connection and enough runs, so a new level can show "No player results yet."

If many players pass at a lower cost, check which parts you can remove or reduce in size.

## 6. Get three stars on an estimate

Estimate levels ask for one number, such as a monthly bill or a number of hosts. The stars depend on how close your answer is to the measured answer:

| Your answer is within | Stars |
|---|---|
| 10 percent | 3 |
| 25 percent | 2 |
| 50 percent | 1 |
| more than 50 percent | 0, the level is not passed |

Use the units that the level asks for, and keep the full value until the last step. [How to do back-of-the-envelope estimates](/guides/back-of-the-envelope-estimation) shows the method.

Order and Choose levels have one right answer. A wrong order or a wrong pick gives no stars. After **Check answer**, the report shows the right answer and why it works.

## 7. Use hints with care

Each level has three hints. Select **Hint** to see the first one, and **Next hint** for the next. The first two point at the area and the idea. The third one gives the move, so it limits the level to two stars. The hint panel says so: "The third hint limits this level to two stars."

The board keeps the hint count even after **Start over**. To keep a chance at three stars on later runs, use only the first two hints.

## Troubleshooting

| Symptom | Cause |
|---|---|
| You pass, but you get one star | Your monthly cost is above the reference design. Cut parts or sizes. |
| You get two stars at a low cost | The third-star check fails. Most often it is p99. Add a cache or remove a hop. |
| The stars stay at two after a perfect run | You opened the third hint on this level. |
| "Too many parts" in the report | The level has a part limit. Remove a part. |
| "Budget" fails in the report | The bill is over the level budget, so the run does not pass. Cut the cost first. |

When you have three stars, select **Share** in the report to send the result. [How to share your system design result](/guides/share-a-system-design) explains the options.
