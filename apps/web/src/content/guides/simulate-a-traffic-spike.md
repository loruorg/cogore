---
title: "How to simulate a traffic spike"
metaTitle: "How to simulate a traffic spike"
description: "Shape a traffic spike, a ramp, a step or a daily wave in the Cogore sandbox, then see which part fails first and how long the system takes to recover."
order: 4
published: 2026-10-30
updated: 2026-10-30
related: [load-test-a-system-design, find-the-bottleneck, back-of-the-envelope-estimation]
cta:
  text: "Open the sandbox, set a Spike curve, and see which part breaks first."
  label: "Open the sandbox"
  href: /sandbox
---

A design that passes at a flat rate can fail when the rate jumps. In the Cogore sandbox you can give each traffic class a curve: a short spike, a ramp, a step, a wave or your own points. Then you run the test and see which part fails first and when.

You need a board with at least one client part and a path to a service. If you do not have one yet, follow [How to load test a system design in your browser](/guides/load-test-a-system-design) first.

## 1. Find your base rate and your peak

Write down two numbers before you open the settings:

- The base rate: the requests per second on a normal minute.
- The peak factor: how many times the base rate the spike reaches. A product launch, a push notification or a sale can multiply traffic by 3, 5 or 10.

Also decide how long the peak lasts. A notification spike can last seconds. A sale can hold a high rate for minutes. If you only know daily users, [How to do back-of-the-envelope estimates](/guides/back-of-the-envelope-estimation) shows how to get from users to requests per second.

## 2. Pick a curve

Open **Test settings**, then open the traffic class under **Traffic**. Set **Requests per second** to your base rate and choose a **Traffic curve**:

| Curve | What the rate does |
|---|---|
| Flat | Stays at the base rate for the whole test. |
| Spike | Goes to base × factor at the curve start, holds for the curve duration, then goes back to the base rate. |
| Step | Goes to base × factor at the curve start and stays there to the end. |
| Ramp | Rises in a straight line from the base rate at 0 s to base × factor at the curve duration, then stays there. |
| Wave | Moves up and down around the base rate. One full wave takes the curve duration. |
| Custom points | Moves in straight lines between the points that you add. |

When you pick any curve other than Flat or Custom points, three fields show: **Curve start (s)**, **Curve factor** and **Curve duration (s)**. They start at 10 s, 3 and 10 s.

> Note: The Ramp curve always starts at 0 s. The simulator does not use **Curve start (s)** for a ramp.

## 3. Set the spike

Set the base rate and the three curve fields.

| Field | Example | Meaning |
|---|---|---|
| Requests per second | 500 | The base rate |
| Curve start (s) | 20 | The spike begins 20 s into the test |
| Curve factor | 4 | The rate goes to 4 × 500 = 2,000 requests per second |
| Curve duration (s) | 15 | The spike lasts from 20 s to 35 s |

Make the test long enough to show the time after the spike. The default test is 600 steps of 0.1 s, which is 60 s. In the example above that leaves 25 s after the spike, so you can see whether the queues drain. To test a longer peak, raise **Test length** under **Time**. The line under the time fields shows the total, for example "The test runs 600 steps of 0.1 s: 60 s of traffic."

For a wave, keep the factor below 2. The wave goes as low as base × (2 − factor), so a factor of 3 takes the rate down to zero at the bottom of each wave.

## 4. Draw your own shape with points

Choose **Custom points** when a real traffic graph does not match a standard curve. Select **Add point** and fill in **Point 1 time (s)** and **Point 1 rate**, then add more points.

- The rate starts at the base rate at 0 s and moves in a straight line to each point.
- After the last point, the rate stays at the last point's value.
- Times must go up from one point to the next. Rates must be zero or more.

A flash sale needs two points. Set **Requests per second** to 200, then add a point at 10 s with a rate of 3,000 and a point at 40 s with a rate of 600. The rate climbs from 200 to 3,000 in the first 10 s, falls to 600 by 40 s, and stays at 600.

## 5. Add targets and run the test

Under **Targets**, add the results that matter during a spike, for example:

- p99 latency, Whole system, At most, 300.
- Error rate, Whole system, At most, 0.01.

Select **Apply settings**, then **Run test**. In the results panel, check **Targets and limits** for Pass or Fail, and **Traffic results** for the error rate of each traffic class.

If a target fails, **First failures** lists the time and the part. A line at 20 s in the example above means the system broke as soon as the spike began. A line at 34 s means it held for a while and then a queue filled up.

## 6. Watch the spike and the recovery

Select **Watch live** to play the run on the board. Use the speed menu to slow it down to 0.25× near the spike. The load bar under each part moves to the warning color at 80 percent and to the hot color at 100 percent. After a test, move the **Replay time** slider to the start of the spike and step through it.

Look at two moments:

1. The start of the spike: which part reaches 100 percent first.
2. The end of the spike: how long the error rate and p99 take to come back down.

A system that survives the spike but needs many seconds to recover has a queue with no room to drain. [How to find the bottleneck in a system design](/guides/find-the-bottleneck) covers the fixes.

## 7. Compare designs with the same spike

Keep the curve and the seed the same, change one thing, and run again. Typical changes:

- Add a cache in front of the database for a read-heavy spike.
- Add a queue and workers so writes wait instead of failing.
- Add copies of the service behind a load balancer.

With the same settings and seed, differences in the results come from the board. Compare **Monthly cost** after each run. A spike that lasts 15 s a day may not justify a design that costs twice as much all month.

## Troubleshooting

| Message or symptom | Fix |
|---|---|
| A spike needs a start time, duration, and factor. | One of the three curve fields is empty. Fill it in. |
| Use a positive curve duration and a nonnegative start time and factor. | The duration must be above 0. Start and factor must be 0 or more. |
| Add at least one traffic point. | The curve is Custom points with no point. Select **Add point**. |
| Traffic points need nonnegative rates and times in increasing order. | Sort the points by time and remove negative values. |
| The spike starts after the test ends. | Raise **Test length**, or move **Curve start (s)** earlier. |
| The wave goes to zero. | Use a curve factor below 2. |

To understand the simulated numbers, read the [concepts](/learn) pages on [queueing](/learn/queueing) and [load shedding](/learn/load-shedding).
