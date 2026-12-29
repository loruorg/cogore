---
title: "How to do back-of-the-envelope estimates"
metaTitle: "How to do back-of-the-envelope estimates"
description: "Turn daily users into requests per second, servers, storage, bandwidth cost and downtime with worked numbers, then test yourself on Cogore Estimate levels."
order: 2
published: 2026-10-30
updated: 2026-10-30
related: [practice-system-design-interviews, simulate-a-traffic-spike, get-three-stars]
cta:
  text: "Try the method on a real question. \"How many boxes?\" gives you a peak load and asks for the number of hosts."
  label: "Play How many boxes?"
  href: /play/signal-05
---

A back-of-the-envelope estimate gives the size of a system in a few lines of arithmetic: requests per second, servers, storage, bandwidth and cost. The goal is the right order of magnitude, so you can choose a design before you measure anything.

You need a pen or a calculator, the inputs of the problem, and a few reference numbers. The [latency, throughput and prices](/numbers) page has the numbers that Cogore uses. At the end, you check your method on an Estimate level.

Suppose a photo app has 2 million daily active users. Each user views 30 photos and uploads 1 photo each day. A photo is 400 KB.

## 1. Write down the inputs and the units

List each input with its unit before you multiply:

| Input | Value |
|---|---|
| Daily active users | 2,000,000 |
| Photo views per user per day | 30 |
| Uploads per user per day | 1 |
| Photo size | 400 KB |
| Copies of each photo | 3 |
| Seconds in a day | 86,400 |

Use decimal units unless the problem says otherwise: 1 KB is 1,000 bytes, 1 GB is 1,000 MB, and 1 TB is 1,000 GB. Cogore Estimate levels say which unit they want, for example "decimal TB". KiB means 1,024 bytes.

## 2. Turn daily counts into requests per second

Divide the daily count by 86,400. For a fast check, use 100,000 seconds: the answer is about 14 percent low, which is close enough to choose a design.

- Views: 2,000,000 × 30 = 60,000,000 a day. 60,000,000 / 86,400 ≈ 694 reads per second.
- Uploads: 2,000,000 × 1 = 2,000,000 a day. 2,000,000 / 86,400 ≈ 23 writes per second.

Traffic is not flat. Multiply the average by a peak factor. If you have no data, use 2 to 3 for a daily cycle and more for launches and live events. With a factor of 3, the peak is about 2,100 reads per second and 70 writes per second.

Size the servers for the peak.

## 3. Count the servers

Servers = peak rate / (rate per vCPU × target CPU use).

Keep a margin for spikes. A target of 60 percent CPU use is common. The [throughput table](/numbers) gives the requests that one vCPU serves in the simulator:

| Part | Requests per second per vCPU |
|---|---|
| API service, compiled | 3,333 |
| API service, Node.js | 1,000 |
| SQL database reads | 15,000 |
| SQL database writes | 2,500 |
| Cache (Redis) | 100,000 |

For the photo API in Node.js: 2,100 / (1,000 × 0.6) = 3.5 vCPU. Round up to 4 vCPU, for example two hosts with 2 vCPU each. Add one more host if the service must survive the loss of one.

## 4. Estimate the storage

Storage = items per day × size × days kept × copies.

- Per day: 2,000,000 × 400 KB = 800,000,000 KB = 800 GB.
- Per year: 800 GB × 365 = 292,000 GB = 292 TB.
- With 3 copies: 876 TB.

List what you excluded. This estimate omits thumbnails, indexes and backups. At the [object storage](/numbers) price of 0.015 USD per GB per month, 876 TB costs about 13,000 USD a month by the end of the year.

## 5. Estimate the bandwidth and its bill

Bytes out = views × size.

- Per day: 60,000,000 × 400 KB = 24,000 GB = 24 TB.
- Per 30 days: 720 TB = 720,000 GB.

The simulator uses 0.06 USD per GB for data sent from servers and 0.01 USD per GB for data sent from a CDN.

- From servers: 720,000 × 0.06 = 43,200 USD a month.
- From a CDN: 720,000 × 0.01 = 7,200 USD a month.

At these prices, use a CDN for the photos. For rates on a link, convert bytes to bits. 1 Gb/s is 125 MB/s.

## 6. Use two more formulas

Requests in flight = rate × time each request stays. At 2,100 requests per second and 80 ms each, about 168 requests are in progress at any moment. That number sizes worker pools and connection pools.

Downtime of a chain: if a request needs every service in a chain, multiply their availabilities. Three services at 99.9 percent give 0.999 × 0.999 × 0.999 ≈ 99.7 percent. A 30-day month has 43,200 minutes, so 0.3 percent is about 130 minutes of downtime.

## 7. Check yourself on an Estimate level

Cogore has Estimate levels in the core path and in the depth worlds. Each one gives the inputs in the brief and asks for one number:

- [How many boxes?](/l/signal-05): hosts for a peak load.
- [Requests in flight](/l/signal-09): requests in progress.
- [The egress bill](/l/signal-07): 30 days of data out and its cost.
- [A year of writes](/l/signal-14): one year of storage.
- [Fifty dependent reads](/l/metal-01): the latency of reads in sequence.
- [Count the nines](/l/guard-17): the downtime of a chain.

To answer:

1. Read the brief and write the inputs with their units.
2. Type the number in **Your estimate**. The field shows the unit, for example "Your estimate (TB)". You can also drag the **Scale**. Each mark is 10 times the mark before it.
3. Select **Check answer**.

An answer within 10 percent earns three stars, within 25 percent two stars, and within 50 percent one star. After the check, the report shows the worked steps of the answer, so you can find where your method went wrong.

## Common mistakes

| Mistake | Fix |
|---|---|
| You size for the average | Multiply by a peak factor before you count servers. |
| You mix bits and bytes | Network links are in bits per second. Divide by 8 for bytes. |
| You forget the copies | Multiply storage by the number of replicas or copies. |
| You use 1,024 where the problem uses 1,000 | Use the unit that the problem names. Decimal TB is 1,000 GB. |
| You run servers at 100 percent | Divide by a target CPU use, such as 0.6. |
| You round too early | Keep the full numbers to the end, then round once. |

For a timed routine that uses these estimates, read [How to practice system design for interviews](/guides/practice-system-design-interviews).
