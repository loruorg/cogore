---
title: "How to load test a system design in your browser"
metaTitle: "Load test a system design in your browser"
description: "Build a system in the Cogore sandbox, send it traffic, set p99 and cost targets, and run a deterministic load test in your browser. No account needed."
order: 3
published: 2026-10-30
updated: 2026-10-30
related: [simulate-a-traffic-spike, find-the-bottleneck, export-and-import-boards]
cta:
  text: "Open the sandbox and run your first test. It is free, it needs no account, and your board stays on your device."
  label: "Open the sandbox"
  href: /sandbox
---

Test a design in your browser before you build it. In the Cogore sandbox, connect the parts on a board and set the traffic and targets. A deterministic simulation runs on your phone or computer and reports a pass or fail for each target. You can run it without an account.

The simulator uses the capacity, latency and price of each part from the Cogore catalog. It does not run your own code. To measure a real service, point a load testing tool at a staging copy of it. Use the sandbox to compare designs before that step.

## 1. Open the sandbox

Go to [the sandbox](/sandbox), or select **Sandbox** in the top bar. The first time, an empty board opens with the line "Add a part to start." Later visits open the same board. To start another one, go to [My boards](/boards) and select **New board**. Boards are saved in this browser, so you can close the tab and come back.

To give the board a name, open **Board file**, type in **Board title**, and leave the field. A title can have up to 200 characters.

## 2. Add the parts

Select **Add part**. On a screen 900 pixels wide or more, the parts list is on the left of the board. On a phone it opens as a sheet over the board.

- Type in **Find a part** to search, for example `cache`, `queue` or `database`.
- Tap a part to add it, or drag it onto the board.
- The parts are in groups such as "Users and clients", "Services", "Caches", "Relational databases" and "Queues and streams". The sandbox has every part.

Every test needs one client part. Start with a small design: **Users**, then **API server**, then **Postgres**. The next part you tap goes to the right of the selected part. Compatible parts connect automatically.

## 3. Connect the parts

A trace carries requests between two parts. To add one:

- With a mouse or a touch screen, drag from the pins of one part to the other part.
- With a keyboard, select the first part, press <kbd>C</kbd>, press an arrow key to pick the target, then press <kbd>Enter</kbd>.

Select a trace to see its settings. To remove a part, select it and press <kbd>Delete</kbd>, or use **Remove part** in its settings. <kbd>Ctrl</kbd>+<kbd>Z</kbd> (<kbd>Cmd</kbd>+<kbd>Z</kbd> on a Mac) undoes the last change.

## 4. Set the traffic

Select **Test settings**. The panel has four groups: Time, Traffic, Limits and Targets. A new board starts with these values:

| Field | Default | What it sets |
|---|---|---|
| Test length | 600 | Number of simulation steps |
| Step size | 0.1 | Seconds in each step, so 600 steps are 60 s of traffic |
| Seed | 1 | The random seed. The same seed gives the same result |
| Traffic name | requests | Lowercase letters, numbers and single hyphens |
| Source client | the first client | The part that sends this traffic |
| Requests per second | 100 | The base rate |
| Traffic curve | Flat | The shape of the rate over time |
| Request size (bytes) | 600 | Bytes sent with each request |
| Response size (bytes) | 4000 | Bytes in each answer |
| Read ratio (0 to 1) | 1 | Share of requests that read. 0.8 means 80 percent reads |

Set **Requests per second** to the load you expect at peak. Set **Read ratio** from your read and write mix. To send a second kind of traffic, select **Add traffic**. Each traffic class has its own source, rate and sizes, and **Primary traffic** selects the main one.

To test a sudden peak instead of a flat rate, read [How to simulate a traffic spike](/guides/simulate-a-traffic-spike).

## 5. Set targets and limits

A target is a result that you want the test to check. Under **Targets**, select **Add target**. A new target starts as p99 latency, at most 200 ms. Each target has four fields:

| Field | Values |
|---|---|
| Metric | p99 latency, p50 latency, Error rate, Throughput, Availability, Monthly cost, Parts and more |
| Target traffic | Whole system, Each traffic class, or one class by name |
| Bound | At most or At least |
| Target value | Latency in milliseconds. Ratios from 0 to 1, so 0.001 is 0.1 percent |

A useful first set is p99 latency at most 200 ms and Error rate at most 0.001.

Limits are rules for the board. Under **Limits** you can set **Monthly budget (USD)**, **Maximum parts**, **Maximum edits**, the allowed regions and the allowed part types. A blank field means no limit.

Select **Apply settings** to keep your changes. If you close the panel without it, the changes are dropped. **Reset settings** goes back to the defaults above. The settings are saved with the board.

## 6. Run the test

Select **Run test**. The button shows "Testing" while the simulator works. When the test ends, the status line says "Test done." and the results panel opens. To open it again later, select **Results**.

The results panel shows:

| Part of the panel | What it shows |
|---|---|
| Heading | "System passed" or "System failed" |
| Summary | Monthly cost, p99 latency and Traffic tested (the simulated time) |
| Traffic results | Requests, errors and p99 latency for each traffic class |
| Targets and limits | Each check, the measured value, and Pass or Fail |
| First failures | The first moments where a part broke a target, if any |
| Monthly invoice | The cost of each part |

Only levels award stars.

To watch the traffic move on the board, select **Watch live**. A speed menu from 0.25× to 16× shows while it runs, and **Pause** stops it. After a test, the **Replay time** slider moves the board to any moment of the run.

## 7. Change one thing and test again

The same board, settings and seed give the same result every time. To compare two designs, keep the seed and change one part or one setting before you run the test again.

If a target fails, select a line under **First failures**. The board moves to that moment and selects the part. [How to find the bottleneck in a system design](/guides/find-the-bottleneck) shows how to read the load on each part and fix it.

To try other random arrivals with the same traffic, change **Seed** and run again. A design with little headroom can pass with one seed and fail with another.

## Troubleshooting

| Message | Cause and fix |
|---|---|
| Add a client part to the board before you run a test. | Shown in **Test settings** when the board has no client. Add **Users** or another part from "Users and clients". |
| Select a client part for requests. Add a client to the board if the list is empty. | The traffic class named `requests` has no source client. Select one in **Source client**, or add a client. |
| Use lowercase letters, numbers, and single hyphens for traffic names. | Rename the traffic class, for example `checkout-api`. |
| Each target needs one nonnegative bound and a valid traffic class. | A target has an empty or negative value, or it names a class that you removed. |
| A spike needs a start time, duration, and factor. | Fill in the three curve fields, or set the curve back to Flat. |
| The test stopped. Check the board and run it again. | The live run ended with an error. Select **Run test** to run the full test again. |
| Settings changed in another tab. Close and reopen this panel to use the new values. | The same board is open twice. Close the panel and open it again. |

To keep a copy of the board and its settings as a file, read [How to export and import a board file](/guides/export-and-import-boards). For the numbers behind each part, see the [latency, throughput and prices](/numbers) page.
