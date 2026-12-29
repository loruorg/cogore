---
description: How many servers for 2000 requests per second? 10 servers of 4 vCPU at 10 ms CPU per request, 60% utilization, 1 spare. Learn the math and test it on a board.
faq:
  - answer: Bursts above 2,000 req/s need capacity sized for the peak rate you must serve within your latency target, not the daily average. A queue or load shedding can absorb bursts lasting seconds, but a queue adds latency and shedding rejects requests.
    question: Do bursts above 2,000 req/s need more servers?
  - answer: "The load balancer does not count as one of the servers you are sizing. It sits outside your server count and gets its own cost line. AWS documents that Elastic Load Balancing \"scales your load balancer as your incoming traffic changes over time.\""
    question: Does the load balancer count as one of the servers?
  - answer: "Sustained for a full day, 2,000 req/s comes to 172,800,000 requests, calculated as 2,000 × 86,400 seconds. Most traffic isn't flat over a day, so a daily total says little about the peak rate, which is what determines how many servers you need."
    question: How many requests per day is 2,000 req/s?
image: /blog/how-many-servers-2000-rps/featured-287399f252ad.webp
image_alt: Illustration for How many servers for 2,000 requests per second?
publishDate: "2026-12-01"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/how-many-servers-2000-rps#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q3414243\",\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-01\",\"description\":\"How many servers for 2000 requests per second? 10 servers of 4 vCPU at 10 ms CPU per request, 60% utilization, 1 spare. Learn the math and test it on a board.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Bursts above 2,000 req/s need capacity sized for the peak rate you must serve within your latency target, not the daily average. A queue or load shedding can absorb bursts lasting seconds, but a queue adds latency and shedding rejects requests.\"},\"name\":\"Do bursts above 2,000 req/s need more servers?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"The load balancer does not count as one of the servers you are sizing. It sits outside your server count and gets its own cost line. AWS documents that Elastic Load Balancing \\\"scales your load balancer as your incoming traffic changes over time.\\\"\"},\"name\":\"Does the load balancer count as one of the servers?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Sustained for a full day, 2,000 req/s comes to 172,800,000 requests, calculated as 2,000 × 86,400 seconds. Most traffic isn't flat over a day, so a daily total says little about the peak rate, which is what determines how many servers you need.\"},\"name\":\"How many requests per day is 2,000 req/s?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q5300\",\"@type\":\"Thing\",\"description\":\"central computer component that executes instructions\",\"name\":\"Central processing unit\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Central_processing_unit\",\"https://www.wikidata.org/wiki/Q5300\",\"https://www.google.com/search?kgmid=/m/01lr2\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q617388\",\"@type\":\"Thing\",\"description\":\"theorem in queueing theory\",\"name\":\"Little's law\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Little%27s_law\",\"https://www.wikidata.org/wiki/Q617388\",\"https://www.google.com/search?kgmid=/m/01980v\"]}],\"name\":\"How many servers for 2,000 requests per second?\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/8YIhHM0cgpKmpV_bv5HuQo955evZoWpb.webp\"},\"url\":\"https://cogore.com/blog/how-many-servers-2000-rps\"},{\"@id\":\"https://cogore.com/blog/how-many-servers-2000-rps#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q3414243\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Addressing Cascading Failures | Google SRE\",\"url\":\"https://sre.google/sre-book/addressing-cascading-failures/\"},{\"@type\":\"CreativeWork\",\"name\":\"M/M/1 queue - Wikipedia\",\"url\":\"https://en.wikipedia.org/wiki/M/M/1_queue\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Connections and Authentication\",\"url\":\"https://www.postgresql.org/docs/current/runtime-config-connection.html\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-01\",\"description\":\"How many servers for 2000 requests per second? 10 servers of 4 vCPU at 10 ms CPU per request, 60% utilization, 1 spare. Learn the math and test it on a board.\",\"headline\":\"How many servers for 2,000 requests per second?\",\"image\":\"https://api.birchseek.com/m/8YIhHM0cgpKmpV_bv5HuQo955evZoWpb.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/how-many-servers-2000-rps#webpage\"},\"keywords\":[\"how many servers for 2000 requests per second\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/how-many-servers-2000-rps#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q5300\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"},{\"@id\":\"https://www.wikidata.org/wiki/Q617388\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1540},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - capacity planning
  - server sizing
  - littles law
  - utilization
  - database bottleneck
title: How many servers for 2,000 requests per second?
updatedDate: "2026-12-27"
---

**How many servers for 2000 requests per second depends on CPU time per request: at 10 ms each, plan on 10 servers of 4 vCPU. The math is 2,000 × 10 / 1,000 = 20 busy cores, divided by a 60% utilization target is 34 cores, so 9 servers plus 1 spare. The count scales linearly with CPU time per request, so replace the assumed 10 ms with a measurement.**

Someone asked you to put a server count next to 2,000 req/s. You'll have to defend it in a design review, an interview or a capacity ticket.

The fleet comes from three inputs: CPU time per request, a utilization target and a spare server. You also need to know which inputs are guesses and which part saturates after the web tier.

> **Key Takeaways**
> - Same 2,000 req/s: 5 ms CPU per request needs 10 cores (17 at 60%); 50 ms needs 100 (167).
> - M/M/1 mean response time is service time over (1 - utilization): 2.5x at 60%, 10x at 90%.
> - Losing one of 10 four-vCPU servers lifts survivor load from 50% to 55.6%.
> - A database that answers fewer than 2,000 req/s saturates first, and more web servers don't help.

## How many servers for 2000 requests per second, step by step

Ten servers of 4 vCPU carry 2,000 req/s when each request costs 10 ms of CPU, the fleet runs at a 60% utilization target and one server stays spare.

```text
1. Rate (given):             2,000 req/s       -> the load to carry
2. CPU per request (guess):  10 ms             -> the cost of one request
3. Busy cores:               2,000 x 10 / 1,000 = 20
                                               -> cores working at 100%
4. Headroom (60% target):    20 / 0.6 = 33.3, round to 34 cores
                                               -> cores to provision
5. Per-server capacity:      4 vCPU            -> cores in one server
6. Servers for the load:     34 / 4 = 8.5, round to 9
7. Spare server (N+1):       9 + 1 = 10        -> fleet count
```

The 4 vCPU in step 5 matches a c7g.xlarge, which has 4 vCPU and 8 GiB of RAM. Count 1 vCPU as 1 core only if that holds on your instance type. If a vCPU is a hardware thread, a server has less capacity and the fleet grows.

Measure the CPU time per request under load before you defend the result. The [system design concepts pages](https://cogore.com/learn) cover the queueing reason for headroom.

The spare changes what a failure does. Ten servers give 40 vCPU, so 20 busy cores is 50% utilization. With one down, 36 vCPU remain and the survivors run at 20 / 36 = 55.6%, under the target. That's the spare's job.

- Without the spare, 9 servers give 36 vCPU. After one failure, 32 vCPU remain and utilization is 20 / 32 = 62.5%, above 60%.

That overshoot is how failures spread. [Google's SRE guidance](https://sre.google/sre-book/addressing-cascading-failures/) says a cascading failure "can occur when a portion of an overall system fails, increasing the probability that other portions of the system fail."

## How many servers for 2000 requests per second under three sizing methods?

The three sizing methods give 20 cores, 20 cores and 100 workers for the same 2,000 req/s, because the third method counts a different resource.

| Method | Formula | Result at 2,000 req/s | What it hides |
| --- | --- | --- | --- |
| Per-vCPU rule of thumb | Assumed req/s per core (a guess) | 100 req/s per core gives 20 cores | The CPU time per request |
| CPU time | cores = req/s × CPU ms / 1,000 | 10 ms gives 20 cores | I/O waits and the utilization target |
| Little's Law | workers in flight = req/s × latency in seconds | 50 ms gives 100 workers | Whether a worker is using CPU or waiting |

The rule of thumb of 100 req/s per core silently assumes 10 ms of CPU per request (1,000 ms / 10 ms). Once you write that CPU time down, it becomes the second method, and you can change it.

At 100% utilization, the core count tracks CPU time per request:

- 5 ms gives 10 cores
- 10 ms gives 20 cores
- 50 ms gives 100 cores

Divide by your utilization target to add headroom.

At 50 ms, 2,000 × 0.05 s = 100 requests in flight, and that count includes requests waiting on a database. Little's Law sizes thread or connection pools, not cores.

Concurrent users and requests in flight are different numbers. Users = rate × (response time + think time), while in flight = rate × response time.

Pick the method by the question you're answering:

- A first guess you'll replace: the rule of thumb.
- The core count of the fleet: CPU time.
- Pool and connection limits: Little's Law.

## Why size for 60% utilization and not 100%?

Sizing for 60% utilization keeps p99 latency flat because waiting time at a server grows without bound as utilization approaches 1.

In an [M/M/1 queue](https://en.wikipedia.org/wiki/M/M/1_queue) (one server, random arrivals, random service times), mean response time equals service time divided by (1 - utilization).

```text
mean response = service time / (1 - utilization)
50% busy: 1 / 0.5 = 2.0x service time
60% busy: 1 / 0.4 = 2.5x service time
90% busy: 1 / 0.1 = 10x service time
```

Moving from 60% to 90% busy multiplies mean response time by 4. The CPU still isn't full.

The 60% target is a choice, not a law. The p99 rises faster than the mean, and real services aren't exactly M/M/1, so treat these multipliers as the shape of the curve rather than a forecast.

Slow responses also cause [retries](https://cogore.com/learn/retries). Clients time out and resend, which adds load to the part that is already slow.

## What breaks after the web tier at 2,000 req/s?

Past the web tier, three limits decide how much of 2,000 req/s gets answered: database capacity, connection pools and the cache hit ratio.

Database load equals 2,000 × (1 - hit ratio), so a 90% hit ratio sends it 200 req/s. Assume the database answers 600 req/s.

At a 70% hit ratio, that database receives 600 req/s and runs at its limit. Its p99 climbs while the web servers sit idle. An eleventh web server adds nothing.

Pools add a second limit: servers × pool size must stay under the database's connection limit. For `max_connections`, the [PostgreSQL documentation](https://www.postgresql.org/docs/current/runtime-config-connection.html) says "The default is typically 100 connections".

Ten servers with 20-connection pools ask for 200, and each added server asks for 20 more.

The fix targets the bottleneck: add a [cache](https://cogore.com/learn/caching), a [read replica](https://cogore.com/learn/read-replicas) or a faster store.

## Which fleet passes at the lowest cost, and what should you measure first?

The cheapest fleet that holds your p99 and error targets passes, and CPU time per request is the first input to measure.

| Fleet | vCPU | Survivors after one failure | Database load |
| --- | --- | --- | --- |
| 10 x 4 vCPU | 40 | 55.6% | 2,000 req/s |
| 5 x 8 vCPU | 40 | 62.5% | 2,000 req/s |
| 5 x 8 vCPU + cache (70% hits) | 40 | 62.5% | 600 req/s |

All three fleets cover the 34 vCPU the load needs, so the CPU check passes. Five larger servers lose 8 vCPU in a failure, which leaves 20 busy cores on 32 vCPU: 62.5%, just above the 60% target.

A 70% hit ratio cuts database load from 2,000 to 600 req/s.

Ten 4-vCPU servers fail more gently, and five 8-vCPU servers mean fewer hosts. Add the cache when the database answers fewer than 2,000 req/s.

Price each fleet on the [Cogore numbers page](https://cogore.com/numbers) or your provider's pricing page. Pick the cheaper fleet if it holds the same p99 and error targets.

Four inputs are guesses:

- 10 ms of CPU per request
- the 60% target
- the 2,000 req/s peak
- the hit ratio

Don't keep them all. Replace the CPU time first with a profiler or load-test figure, then rerun cores = req/s × ms / 1,000.

## Frequently asked questions

### Do bursts above 2,000 req/s need more servers?

Size for the peak rate you must serve within your latency target; the daily average hides it. A queue or load shedding can absorb bursts lasting seconds, but a queue adds latency and shedding rejects requests.

### Does the load balancer count as one of the servers?

The load balancer sits outside your server count and gets its own cost line.

### How many requests per day is 2,000 req/s?

Sustained all day, it's 2,000 × 86,400 = 172,800,000 requests. Most traffic isn't flat, so a daily total says little about the peak rate.

## Work out how many servers for 2000 requests per second on a board

Take your measured CPU time per request, rerun the core count, and put the resulting fleet on a board to see which part saturates first. [Play the first level](https://cogore.com/play/signal-01) to start.

## Sources

[Addressing Cascading Failures | Google SRE](https://sre.google/sre-book/addressing-cascading-failures/) · [M/M/1 queue - Wikipedia](https://en.wikipedia.org/wiki/M/M/1_queue) · [PostgreSQL Documentation: Connections and Authentication](https://www.postgresql.org/docs/current/runtime-config-connection.html)

Facts checked on 27 December 2026 against 3 sources.
