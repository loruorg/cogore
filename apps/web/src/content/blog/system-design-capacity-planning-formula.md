---
description: What is the system design capacity planning formula? Divide requests/day by 86,400 s, apply a peak factor, divide by part capacity, add a node. Get the steps.
faq:
  - answer: Convert users to requests/day, divide by 86,400 s for average req/s, then multiply by a labeled peak factor. Divide peak req/s by per-part capacity at target utilization, round up, and add one part. Check p99 latency and USD/mo against your targets.
    question: How do you calculate capacity planning for a system?
  - answer: Assuming each user sends 20 requests per day, 1 million users come to about 231 requests per second on average. That is 20,000,000 requests divided by 86,400 seconds. With an assumed peak factor of 3, peak is about 694 req/s.
    question: How many requests per second is 1 million users per day?
  - answer: Use the ratio of your busiest minute to the daily average request rate, taken from your own logs. With no logs, pick an assumption, label it as one in the plan, and revise it after launch. For example, an assumed peak factor of 3 turns 231 req/s average into about 694 req/s.
    question: What peak factor should I use?
  - answer: A server needs enough headroom that p99 latency stays under target at peak load. Assume 60% utilization as a starting point, then load test by raising the request rate until p99 crosses the target. Then set utilization below that crossing point.
    question: How much headroom should a server have?
  - answer: "Little's Law is used to estimate how many requests are in flight at once from the request rate and latency. The formula is concurrent requests = req/s × seconds per request. At 694 req/s and an assumed 0.2 s latency, about 139 requests are in flight."
    question: "What is Little's Law used for in capacity planning?"
image: /blog/system-design-capacity-planning-formula/featured-5416e87b1ac8.webp
image_alt: "Illustration for System design capacity planning formula: 5 steps"
publishDate: "2026-11-06"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/system-design-capacity-planning-formula#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-06\",\"description\":\"What is the system design capacity planning formula? Divide requests/day by 86,400 s, apply a peak factor, divide by part capacity, add a node. Get the steps.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Convert users to requests/day, divide by 86,400 s for average req/s, then multiply by a labeled peak factor. Divide peak req/s by per-part capacity at target utilization, round up, and add one part. Check p99 latency and USD/mo against your targets.\"},\"name\":\"How do you calculate capacity planning for a system?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Assuming each user sends 20 requests per day, 1 million users come to about 231 requests per second on average. That is 20,000,000 requests divided by 86,400 seconds. With an assumed peak factor of 3, peak is about 694 req/s.\"},\"name\":\"How many requests per second is 1 million users per day?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Use the ratio of your busiest minute to the daily average request rate, taken from your own logs. With no logs, pick an assumption, label it as one in the plan, and revise it after launch. For example, an assumed peak factor of 3 turns 231 req/s average into about 694 req/s.\"},\"name\":\"What peak factor should I use?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A server needs enough headroom that p99 latency stays under target at peak load. Assume 60% utilization as a starting point, then load test by raising the request rate until p99 crosses the target. Then set utilization below that crossing point.\"},\"name\":\"How much headroom should a server have?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Little's Law is used to estimate how many requests are in flight at once from the request rate and latency. The formula is concurrent requests = req/s × seconds per request. At 694 req/s and an assumed 0.2 s latency, about 139 requests are in flight.\"},\"name\":\"What is Little's Law used for in capacity planning?\"}],\"name\":\"System design capacity planning formula: 5 steps\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/G-yEFTB7uaEHtTAqRa_2RbgeoULAovvE.webp\"},\"url\":\"https://cogore.com/blog/system-design-capacity-planning-formula\"},{\"@id\":\"https://cogore.com/blog/system-design-capacity-planning-formula#article\",\"@type\":\"BlogPosting\",\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Site Reliability Engineering: Introduction\",\"url\":\"https://sre.google/sre-book/introduction/\"},{\"@type\":\"CreativeWork\",\"name\":\"Cogore: learn system design by playing\",\"url\":\"https://cogore.com/\"},{\"@type\":\"CreativeWork\",\"name\":\"Using load shedding to avoid overload (Amazon Builders' Library)\",\"url\":\"https://aws.amazon.com/builders-library/using-load-shedding-to-avoid-overload/\"},{\"@type\":\"CreativeWork\",\"name\":\"Addressing Cascading Failures (Site Reliability Engineering)\",\"url\":\"https://sre.google/sre-book/addressing-cascading-failures/\"},{\"@type\":\"CreativeWork\",\"name\":\"Apache JMeter User's Manual: Component Reference\",\"url\":\"https://jmeter.apache.org/usermanual/component_reference.html#Constant_Throughput_Timer\"},{\"@type\":\"CreativeWork\",\"name\":\"Target tracking scaling policies for Application Auto Scaling\",\"url\":\"https://docs.aws.amazon.com/autoscaling/application/userguide/application-auto-scaling-target-tracking.html\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-06\",\"description\":\"What is the system design capacity planning formula? Divide requests/day by 86,400 s, apply a peak factor, divide by part capacity, add a node. Get the steps.\",\"headline\":\"System design capacity planning formula: 5 steps\",\"image\":\"https://api.birchseek.com/m/G-yEFTB7uaEHtTAqRa_2RbgeoULAovvE.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/system-design-capacity-planning-formula#webpage\"},\"keywords\":[\"system design capacity planning formula\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/system-design-capacity-planning-formula#webpage\"},\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":3114},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - capacity planning
  - system design
  - peak traffic
  - p99 latency
  - load testing
  - redundancy
title: "System design capacity planning formula: 5 steps"
updatedDate: "2026-12-27"
---

**The system design capacity planning formula divides requests/day by 86,400 s for average req/s, multiplies by a labeled peak factor for peak req/s, divides by per-part capacity at target utilization for parts needed, then adds 1 part for failure. A design is done only when p99 latency and USD/mo both pass.**

Engineers sizing a new service start with a traffic number and must name a server count before anyone pays for it. That's the job of the system design capacity planning formula. Candidates in system design interviews face the same step on a whiteboard.

After working through the chain below, you can turn users per day into a part count, check it against the loss of one node, size storage and bandwidth, and test the result against p99 and cost targets.

> **Key Takeaways**
> - System capacity equals the smallest capacity along the request path, so find the part that saturates first.
> - After one node fails, the survivors must still carry peak traffic at target utilization.
> - When two designs pass the p99 and error targets, the cheaper one is the better design.
> - Every capacity figure needs a source or an explicit "assumption" label.

## What limits capacity in system design?

A system's capacity is the smallest capacity of any part on its request path. Capacity is the most work a part can do each second, so if 2,000 req/s reach a database that answers 1,000 req/s, the system serves 1,000 req/s and the rest queue or fail.

![Illustration for What limits capacity in system design?](/blog/system-design-capacity-planning-formula/image-1-212a83aab92c.webp)

In that checkout case (both rates are assumptions), the database saturates because it receives more work each second than it finishes. The gap is 2,000 - 1,000 = 1,000 req/s.

The backlog grows by 1,000 requests every second. Each waiting request adds latency, and once timeouts fire, the waiting requests become errors.

Adding servers in front of the database doesn't raise that number. They only push more traffic at the same limit.

Every part has its own capacity, in its own unit:

- A server handles requests each second, set by CPU and memory.
- A cache answers lookups each second.
- A database answers queries each second.
- A queue accepts and delivers messages each second.

The [Cogore numbers page](https://cogore.com/numbers) lists the latency ladder and the throughput of each part.

A bare range hides the conditions behind it. An assumed range such as "a cache does 100,000 to 500,000 ops/s" doesn't state the hardware, the payload size, the number of client connections or whether commands were batched.

Move that cache to a 2 vCPU machine and the number may no longer hold. A throughput figure is usable only with the hardware and test setup it was measured on.

Without that setup, label the figure an assumption. Confirm it with a load test on your own hardware before you size a fleet around it.

## What is the system design capacity planning formula?

The system design capacity planning formula is a chain of one multiplication, one division by 86,400 s, one more multiplication and one final division, and it turns users per day into a server count. Each step uses the output of the step before it.

1. Write down the inputs and label each as an assumption. None of these four numbers is a measurement, so replace them with your own traffic logs and a load test of one server.

```text
users/day            = 2,160,000      (assumption)
requests/user        = 10             (assumption)
peak factor          = 8              (assumption)
per-server capacity  = 500 req/s      (assumption)
```

2. Convert users to requests per day, then to average req/s, by dividing by the 86,400 s in a day. A common mistake is to skip this step and size from daily totals.

```text
requests/day  = 2,160,000 users/day x 10 requests/user
              = 21,600,000 requests/day
average req/s = 21,600,000 requests/day / 86,400 s/day
              = 250 req/s
```

3. Multiply by the peak factor. The factor of 8 is an assumption; measure yours by taking your busiest minute from request logs and dividing it by your daily average.

```text
peak req/s = 250 req/s x 8 = 2,000 req/s
```

4. Divide by per-part capacity and round up. Take the real per-server throughput and the USD/mo price from cogore.com/numbers or from your own load test. Multiply parts by price for a cost line to read next to your p99 target.

```text
parts needed = 2,000 req/s / 500 req/s per server
             = 4 servers
spare parts  = N+1 check and target utilization (next section)
cost         = 4 servers x price (USD/mo per server)
```

5. Check the count against peak, not against the average. Sizing on the average gives a number that looks safe and fails at the first busy minute.

```text
average-based count = ceil(250 req/s / 500 req/s per server) = 1 server
load at peak        = 2,000 req/s / (1 x 500 req/s) = 4.0 (400% of rated capacity)
unserved at peak    = 2,000 req/s - 500 req/s = 1,500 req/s
```

One server saturates at 500 req/s. The other 1,500 req/s wait in queues or fail, and p99 latency follows the queue.

The count sized on peak is 4 servers. That's the output the system design capacity planning formula carries forward. Those 4 servers still run at 100% of their rated capacity at peak, with no room for a burst or a lost node.

## Why can't a part run at 100% of its capacity?

A part can't run at 100% of its capacity because requests arrive at random, and a burst that hits a part with no idle time forms a line that never fully drains.

A checkout lane that's 50% busy rarely makes a customer wait. At 95% busy, a line forms and stays.

A simple queue model shows why. With an assumed 10 ms of service time:

```text
W = S / (1 - utilization)      S = 10 ms (assumption)
50% busy: 10 / 0.50 =   20 ms
90% busy: 10 / 0.10 =  100 ms
99% busy: 10 / 0.01 = 1,000 ms
```

Throughput barely changes across that range, but latency grows 50 times. The slowest 1% of requests suffer most, so p99 breaks before throughput does.

Concurrency, req/s and latency are tied together:

```text
concurrent requests = req/s x latency in s
2,000 req/s x 0.050 s = 100 concurrent requests    (50 ms is an assumption)
100 / 4 servers       = 25 concurrent per server
```

If each server's connection pool allows 20, then 5 requests per server wait for a slot, and that wait adds to latency.

If latency climbs to 100 ms, concurrency doubles to 200, or 50 per server. Slow answers raise concurrency, and higher concurrency slows answers.

[Google's SRE introduction](https://sre.google/sre-book/introduction/) covers demand forecasting and capacity planning. It describes the job as "ensuring that there is sufficient capacity and redundancy to serve projected future demand with the required availability". Headroom is that redundancy, kept as idle time on each part.

So size each part for a target utilization below 100%, and put that target into the system design capacity planning formula. Treat a target of 60 to 70% as an assumption and verify it with a load test on one part.

Raise req/s in steps, record p99 at each step, and find the rate where p99 crosses your target. Divide that rate by the part's rated capacity to get your own number.

```text
parts needed = peak req/s / (per-part capacity x target utilization)
2,000 / (500 x 0.65) = 6.15, so 7 parts    (500 req/s and 65% are assumptions)
```

In Cogore, [busy parts glow hot](https://cogore.com/) and slow down, so you can watch this curve form. Load a part toward its limit in the [sandbox](https://cogore.com/sandbox) and note where p99 starts to climb.

## How much capacity is left after one node fails?

After one node fails, the capacity left is the survivor count times per-node capacity at target utilization, and that product must still be at least peak req/s. The check takes four steps.

1. Count the survivors by subtracting 1 from the node count, since the dead node's traffic moves to the others and isn't spare capacity.
2. Multiply by per-node capacity at your target utilization, not the rated maximum.
3. Compare with peak req/s and write the verdict. Running 3 nodes against adding a fourth looks like this:

```text
Assumed: peak 2,000 req/s; 700 req/s per node at target utilization
Parts needed: 2,000 / 700 = 2.86 -> 3
3 nodes, 1 lost: 2 survivors x 700 = 1,400 req/s vs 2,000 req/s -> FAIL (600 req/s short)
4 nodes, 1 lost: 3 survivors x 700 = 2,100 req/s vs 2,000 req/s -> PASS
```

4. Price the extra node. Take one node's monthly price from cogore.com/numbers and set it beside the p99 and error targets it protects. If the fourth node costs less than a missed checkout target, buy it.

In the 3-node case, each survivor receives 1,000 req/s against 700 req/s of capacity at target utilization. Queues grow and p99 climbs.

[Google's SRE guidance](https://sre.google/sre-book/addressing-cascading-failures/) defines the next step: "A cascading failure is a failure that grows over time as a result of positive feedback." The survivors slow down, time out and drop out, so their share lands on the last node.

If you can't add a node, [load shedding](https://cogore.com/learn/load-shedding) caps the damage. Amazon's Builders' Library covers this response in ["Using load shedding to avoid overload"](https://aws.amazon.com/builders-library/using-load-shedding-to-avoid-overload/).

The service rejects the 600 req/s it can't serve, so the other 1,400 req/s keep their p99. The cost is 600 rejected requests every second, 30% of traffic.

Shedding stops helping when that share breaks the error target. At that point the system fails on purpose, and the only fix that's left is more capacity.

## How do you size storage and bandwidth?

You size storage by multiplying raw bytes by retention, replication and backup copies, and you size bandwidth by converting peak bytes per second to bits per second and comparing the result with a link's capacity. Every input below extends the checkout case and is an assumption you replace with your own.

1. Label the storage inputs: 1,000,000 orders/day, 2,000 bytes/order, 90 days of retention, 3 replicas and 2 backup copies. Replicas keep the system running after a node loss. Backups protect against deletes and bad deploys, so a replica never counts as a backup.

2. Multiply, then add backups. Each backup is one full copy of the retained data.

```text
GB = records/day x bytes/record x retention days x replication factor + backup copies
raw        = 1,000,000 x 2,000 bytes x 90 days = 180 GB
replicated = 180 GB x 3 replicas               = 540 GB
backups    = 180 GB x 2 copies                 = 360 GB
total      = 540 GB + 360 GB                   = 900 GB
```

3. Compare with one node. If the data or the write rate exceeds what one node holds or accepts, split it across nodes with [partitioning](https://cogore.com/learn/partitioning). Each node then stores a share of the 180 GB, and each share still gets its replicas.

4. Price the total. Read the storage price in USD/mo from the prices table at cogore.com/numbers and apply it to 900 GB, so the cost target and the estimate share one source.

5. Convert peak traffic to bits. Assume a 20,000-byte response at the 2,000 req/s checkout peak. Links are rated in bits per second, so multiply bytes by 8; skipping that step understates the load by a factor of 8.

```text
2,000 req/s x 20,000 bytes x 8 = 320,000,000 bits/s = 320 Mbit/s
```

6. Write the pass or fail line. Read the link capacity from the links and buses table at cogore.com/numbers. Set a target utilization as an assumption and check it with a load test on your own link.

```text
PASS if 320 Mbit/s <= link capacity x target utilization
FAIL otherwise: add a link, compress responses or move bytes to a CDN
```

The finished estimate is one total in GB, one price in USD/mo and one bandwidth line that says PASS. A FAIL means the link saturates before the servers do, which makes the link the part that limits the checkout path.

## When do a cache, a queue and a replica stop helping?

A cache, a queue or a replica stops helping when the load it removes is not the load that saturates the part, or when its own limit is crossed.

| Technique | Load it cuts | Cost | Stops helping when |
| --- | --- | --- | --- |
| Cache | Database reads | Memory, invalidation logic | Low hit rate, stampede on expiry, stale data |
| Queue | Burst load on workers | Added delay, one more part | Average arrival rate exceeds drain rate |
| Read replica | Reads on the primary | Extra node, replication lag | Writes dominate, or lag shows stale reads |
| Load shedding | Traffic past the limit | Rejected requests | Core traffic alone exceeds capacity |

[Caching](https://cogore.com/learn/caching) lowers the req/s that reach the database. The hit rate here is an assumption, so measure it on real traffic:

```text
db req/s = peak req/s x (1 - hit rate)
         = 2,000 x (1 - 0.80) = 400 req/s
at hit rate 0.50: 2,000 x (1 - 0.50) = 1,000 req/s
```

A fall in hit rate from 80% to 50% multiplies database load by 2.5. When a popular key expires, every request for it misses at once and all of them reach the database.

A queue holds work while workers catch up. If arrivals average 1,200 req/s and workers drain 1,000 req/s, the backlog grows by 200 messages each second, or 12,000 after one minute.

[Backpressure](https://cogore.com/learn/backpressure) tells producers to slow down before that backlog turns into lag nobody can wait out.

A [read replica](https://cogore.com/learn/read-replicas) copies the primary and answers reads only. Every write still lands on the primary, and a read sent to a lagging replica can return old data.

Load shedding rejects requests past a limit so the core path keeps its p99. The price is failed requests for the traffic it drops.

Each technique fits a different load:

- A cache fits read-heavy paths with repeated keys and tolerable staleness.
- A queue fits bursty work that can wait, such as emails or receipts.
- A read replica fits read-heavy databases where slightly old reads are acceptable.
- Load shedding fits overload that would otherwise take down checkout.

Multi-stage problems that combine these techniques are on the [challenges page](https://cogore.com/challenges).

## How do you check the system design capacity planning formula against p99 and cost?

You check the capacity formula against p99 and cost by writing one line that tests the design against both targets, then measuring the running system against that line.

1. Write the check line with your own numbers. The example assumes 500 req/s per part, 38 USD/mo per part, a 250 USD/mo cap and a 200 ms p99 target.

```text
5 parts x 38 USD/mo = 190 USD/mo    vs cap 250 USD/mo    ok
predicted p99 184 ms                vs target 200 ms     ok
N+1 peak: 4 x 500 req/s = 2,000     vs peak 2,000 req/s  ok
result: PASS
```

One failed line means FAIL: change the design and rerun. Among designs that pass, the cheaper one is better.

2. Set the arrival rate from the estimate. [The Apache JMeter manual](https://jmeter.apache.org/usermanual/component_reference.html#Constant_Throughput_Timer) says the Constant Throughput Timer "introduces variable pauses, calculated to keep the total throughput (in terms of samples per minute) as close as possible to a given figure." The unit is per minute, so 2,000 req/s becomes 120,000 samples/min.

A fixed thread count with no timer lets latency set the rate. A slow system then receives less load and looks healthier than it is.

3. Read concurrency against Little's Law. Concurrent requests equal arrival rate times mean latency: 2,000 req/s x 0.05 s = 100 requests in flight (assuming a 50 ms mean).

If the test shows far more, latency is above your estimate and a part is saturating. Find it before you trust the server count.

4. Wire monitoring to scaling. [The Application Auto Scaling documentation](https://docs.aws.amazon.com/autoscaling/application/userguide/application-auto-scaling-target-tracking.html) says it "creates and manages the CloudWatch alarms that trigger the scaling policy." CloudWatch supplies the metric, and the scaling policy takes the action.

Keep the minimum at 5 parts so a node loss never drops you below the N+1 line.

Test the same line on a board in the [Cogore sandbox](https://cogore.com/sandbox). The simulation is deterministic, so the same design gives the same result.

The latency ladder, throughput and prices used throughout are Cogore's own published numbers at cogore.com/numbers. For a real bill, use your provider's pricing page.

## Frequently asked questions

### How do you calculate capacity planning for a system?

Convert users to requests/day, divide by 86,400 s for average req/s, then multiply by a labeled peak factor. Divide peak req/s by per-part capacity at target utilization, round up, and add one part. Check p99 latency and USD/mo against your targets.

### How many requests per second is 1 million users per day?

If each user sends an assumed 20 requests/day, the average is 20,000,000 ÷ 86,400 s = 231 req/s. With an assumed peak factor of 3, peak is about 694 req/s.

### What peak factor should I use?

Use the ratio of your busiest minute to the daily average, taken from your own logs. With no logs, pick a labeled assumption and revise it after launch.

### How much headroom should a server have?

A server needs enough headroom that p99 stays under target at peak. Assume 60% utilization as a starting point, then load test: raise the rate until p99 crosses the target, and set utilization below that point.

### What is Little's Law used for in capacity planning?

Little's Law links concurrency to rate and latency: concurrent requests = req/s × seconds per request. At 694 req/s and an assumed 0.2 s latency, about 139 requests are in flight.

## Next steps: test the system design capacity planning formula on a board

The system design capacity planning formula becomes practice once you write it for your system, measure its inputs and run it on a board.

- Today, write the chain for your own system, from requests/day to parts needed. Label every assumption (peak factor, per-part capacity, target utilization) so a teammate can challenge each one.
- This week, load test one part against its rated capacity. Record peak req/s against average req/s, then replace your assumed peak factor with the measured one.
- Then play [the first level](https://cogore.com/play/signal-01) and test the chain on a board.

## Sources

[Site Reliability Engineering: Introduction](https://sre.google/sre-book/introduction/) · [Cogore: learn system design by playing](https://cogore.com/) · [Addressing Cascading Failures (Site Reliability Engineering)](https://sre.google/sre-book/addressing-cascading-failures/) · [Using load shedding to avoid overload (Amazon Builders'…](https://aws.amazon.com/builders-library/using-load-shedding-to-avoid-overload/) · [Apache JMeter User's Manual: Component Reference](https://jmeter.apache.org/usermanual/component_reference.html#Constant_Throughput_Timer) · [Target tracking scaling policies for Application Auto…](https://docs.aws.amazon.com/autoscaling/application/userguide/application-auto-scaling-target-tracking.html)

Facts checked on 27 December 2026 against 6 sources.
