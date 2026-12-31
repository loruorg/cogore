---
description: What is tail latency amplification? A request is as slow as its slowest parallel call, so 1% slow calls hit 63% of requests at N=100. Learn the 4 fixes.
faq:
  - answer: "A high p99 is not the same as the fan-out tail effect, because p99 measures one service. The fan-out effect happens when a request waits on N parallel calls: a rare per-call slow event, p, becomes a request-level event with probability 1 - (1 - p)^N, often far above p."
    question: Is a high p99 the same as the fan-out tail effect?
  - answer: There is no fixed percentile that counts as the tail. p99 and p99.9 are common, and the right one depends on your fan-out through 1 - (1 - p)^N. In that formula, p is the rare per-call slow event and N is the number of parallel calls a request waits on.
    question: What percentile counts as the tail?
  - answer: Adding more servers fixes the tail only when it comes from queueing on a saturated part. A fan-out that still waits on N calls gains nothing from extra capacity, and more shards can raise N, which raises the request-level probability 1 - (1 - p)^N.
    question: Does adding more servers fix it?
image: /blog/tail-latency-amplification/featured-c7de0f1cd862.webp
image_alt: Illustration for What is tail latency amplification, and 4 fixes
publishDate: "2026-12-26"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/tail-latency-amplification#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q140133810\",\"@type\":\"Thing\",\"name\":\"Tail latency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Tail_latency\",\"https://www.wikidata.org/wiki/Q140133810\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q19033\",\"@type\":\"Thing\",\"description\":\"sum of a collection of numbers divided by the number of numbers in the collection\",\"name\":\"Arithmetic mean\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Arithmetic_mean\",\"https://www.wikidata.org/wiki/Q19033\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-26\",\"description\":\"What is tail latency amplification? A request is as slow as its slowest parallel call, so 1% slow calls hit 63% of requests at N=100. Learn the 4 fixes.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A high p99 is not the same as the fan-out tail effect, because p99 measures one service. The fan-out effect happens when a request waits on N parallel calls: a rare per-call slow event, p, becomes a request-level event with probability 1 - (1 - p)^N, often far above p.\"},\"name\":\"Is a high p99 the same as the fan-out tail effect?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"There is no fixed percentile that counts as the tail. p99 and p99.9 are common, and the right one depends on your fan-out through 1 - (1 - p)^N. In that formula, p is the rare per-call slow event and N is the number of parallel calls a request waits on.\"},\"name\":\"What percentile counts as the tail?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Adding more servers fixes the tail only when it comes from queueing on a saturated part. A fan-out that still waits on N calls gains nothing from extra capacity, and more shards can raise N, which raises the request-level probability 1 - (1 - p)^N.\"},\"name\":\"Does adding more servers fix it?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q28134000\",\"@type\":\"Thing\",\"description\":\"emergency technique used in information systems, especially web services, to avoid overloading the system\",\"name\":\"Load Shedding\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_Shedding\",\"https://www.wikidata.org/wiki/Q28134000\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q322202\",\"@type\":\"Thing\",\"description\":\"form of automatic memory management\",\"name\":\"Garbage collection\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Garbage_collection_(computer_science)\",\"https://www.wikidata.org/wiki/Q322202\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q226995\",\"@type\":\"Thing\",\"description\":\"middle quantile of a data set or probability distribution\",\"name\":\"Median\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Median\",\"https://www.wikidata.org/wiki/Q226995\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1120519\",\"@type\":\"Thing\",\"description\":\"journal\",\"name\":\"Communications of the ACM\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Communications_of_the_ACM\",\"https://www.wikidata.org/wiki/Q1120519\"]}],\"name\":\"What is tail latency amplification, and 4 fixes\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/KhBmJo8l-yyk8oY2GbEtplbBjMPZMJQg.webp\"},\"url\":\"https://cogore.com/blog/tail-latency-amplification\"},{\"@id\":\"https://cogore.com/blog/tail-latency-amplification#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q140133810\"},{\"@id\":\"https://www.wikidata.org/wiki/Q19033\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"What is tail latency? Why p99 spikes when averages look fine\",\"url\":\"https://clickhouse.com/resources/engineering/tail-latency\"},{\"@type\":\"CreativeWork\",\"name\":\"Timeouts, retries and backoff with jitter\",\"url\":\"https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/\"},{\"@type\":\"CreativeWork\",\"name\":\"Request hedging | gRPC\",\"url\":\"https://grpc.io/docs/guides/request-hedging/\"},{\"@type\":\"CreativeWork\",\"name\":\"The Tail at Scale\",\"url\":\"https://www.barroso.org/publications/TheTailAtScale.pdf\"},{\"@type\":\"CreativeWork\",\"name\":\"Retry | gRPC\",\"url\":\"https://grpc.io/docs/guides/retry/\"},{\"@type\":\"CreativeWork\",\"name\":\"Addressing Cascading Failures\",\"url\":\"https://sre.google/sre-book/addressing-cascading-failures/\"},{\"@type\":\"CreativeWork\",\"name\":\"p99 vs average latency\",\"url\":\"https://cogore.com/blog/p99-vs-average-latency\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-26\",\"description\":\"What is tail latency amplification? A request is as slow as its slowest parallel call, so 1% slow calls hit 63% of requests at N=100. Learn the 4 fixes.\",\"headline\":\"What is tail latency amplification, and 4 fixes\",\"image\":\"https://api.birchseek.com/m/KhBmJo8l-yyk8oY2GbEtplbBjMPZMJQg.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/tail-latency-amplification#webpage\"},\"keywords\":[\"what is tail latency amplification\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/tail-latency-amplification#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q28134000\"},{\"@id\":\"https://www.wikidata.org/wiki/Q322202\"},{\"@id\":\"https://www.wikidata.org/wiki/Q226995\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1120519\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1254},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - tail latency
  - p99
  - fan-out
  - request hedging
  - retry budgets
  - load shedding
title: What is tail latency amplification, and 4 fixes
updatedDate: "2026-12-31"
---

**Tail latency amplification is when a request waiting on N parallel calls is as slow as its slowest call, so the chance it hits a slow tail is 1 - (1 - p)^N. With p = 1% and N = 100, that chance is about 63%, as [ClickHouse's tail latency guide](https://clickhouse.com/resources/engineering/tail-latency) works out: a rare per-service event becomes a common user-facing one. The fixes are to cut fan-out, hedge requests, budget retries and shed load.**

Your page calls a dozen backends and waits for every reply. Each backend meets its own p99 target, every dashboard is green, and users still wait. The delay sits in the slow end of [latency](https://cogore.com/learn), which averages and medians skip.

If you're asking what is tail latency amplification, the formula and fixes below let you compute it for your own fan-out. Then you can pick the cheapest fix that still meets your p99 target.

> **Key Takeaways**
> - Hedging and retries add load, so they help only when parts have spare capacity.
> - Touching fewer partitions per request removes fan-out instead of masking it.

## What is tail latency amplification?

It happens when a request waits on N parallel calls and finishes only when the slowest one does. If each call lands in its slow tail with probability p, the request does with probability 1 - (1 - p)^N.

![Illustration for What is tail latency amplification?](/blog/tail-latency-amplification/image-1-13aada76aab7.webp)

The math takes three steps:

```text
P(one call is fast)     = 1 - p
P(all N calls are fast) = (1 - p)^N
P(at least one is slow) = 1 - (1 - p)^N

p = 0.01, N = 100:
0.99^100 = about 0.366
1 - 0.366 = about 0.634, so about 63%
```

Dean and Barroso set out this effect in ["The Tail at Scale"](https://www.barroso.org/publications/TheTailAtScale.pdf) (Communications of the ACM, 2013).

At two values of p, the formula gives:

| Fan-out N | Requests in the tail at p = 1% | Requests in the tail at p = 0.1% |
|---|---|---|
| 1 | 1% | 0.1% |
| 10 | 9.6% | about 1.0% |
| 100 | 63.4% | about 9.5% |
| 1000 | about 100% | about 63.2% |

These values come from the formula; they aren't measurements.

A serial chain doesn't behave the same way. When calls run one after another, the latencies add: total = hop 1 + hop 2 + ... + hop N, so every hop contributes its own delay.

In a parallel fan-out the total is the maximum, so one bad call sets the result for the whole request. The latency figures the simulator uses for each part are on the [numbers page](https://cogore.com/numbers).

## Why does p99 climb while the mean looks fine?

The p99 climbs because each backend's slow tail comes from a part running near its capacity, and because a mean describes one typical call while a user waits on the slowest of many.

Assume a page calls 40 backends. Each can answer 1,000 req/s and receives 950 req/s, so each runs at 95% utilization. The mean per-backend latency looks fine, yet user p99 climbs.

[Dean and Barroso's paper](https://www.barroso.org/publications/TheTailAtScale.pdf) lists other sources of variability, including garbage collection pauses and background maintenance such as compaction competing for the same resources. A cache miss also goes to a slower store, and a retry adds load to a part already close to its limit.

If 1% of a backend's calls are slow, the mean and the median barely move. A user request is a maximum over 40 calls, so it is slow when any one call is:

```text
P(at least one slow) = 1 - 0.99^40 = 1 - 0.669 = 33.1%
```

Percentiles from different services can't be averaged into a user-level p99, which is why [p99 and average latency answer different questions](https://cogore.com/blog/p99-vs-average-latency).

Sessions add a second multiplier. If each request has chance q of hitting the tail and a session makes k requests:

```text
P(at least one slow) = 1 - (1 - q)^k
q = 1%, k = 50: 1 - 0.99^50 = 1 - 0.605 = 39.5%
```

Heavy users and long sessions hit the tail far more often than 1% of the time, so don't judge the user experience by one request.

## How do you shrink the fan-out tail?

You shrink the tail by removing fan-out first, then adding the other fixes in order of cost, and stopping at the first design that meets your p99 target.

Reducing fan-out removes the exponent. Touch fewer partitions per request, cache hot results, and choose a partition key so a request lands on one shard. Per [ClickHouse's worked numbers](https://clickhouse.com/resources/engineering/tail-latency), at p = 1%, dropping N from 100 to 1 cuts the request-level chance from 63% to 1%.

The cost: a bad key creates a hot shard, and a cache adds staleness and a cold-start miss path. The [concept pages on cogore.com/learn](https://cogore.com/learn) cover caching and partitioning.

A hedged request sends a second copy after a hedge delay and takes the first reply. In [the paper's benchmark](https://www.barroso.org/publications/TheTailAtScale.pdf), a hedge sent after a 10 ms delay cut p99.9 for 1,000 BigTable reads across 100 servers from 1,800 ms to 74 ms, with 2% more requests.

[gRPC's hedging policy](https://grpc.io/docs/guides/request-hedging/) sets `maxAttempts` and `hedgingDelay`, and its [retry throttling](https://grpc.io/docs/guides/retry/) caps the extra load. With no spare capacity, the extra load pushes a near-saturated part into queueing and the tail gets worse.

A tied request is enqueued on two servers, and each copy cancels the other when it starts. The paper notes a window of one average network message delay in which both can still run, because the cancellation is still in flight.

Timeouts need retry budgets. Set the timeout from a latency percentile of the downstream service and cap retries. [The AWS Builders' Library](https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/) says a retrying client spends more of the server's time to get a higher chance at success. Unbudgeted retries multiply load during an incident and start a retry storm.

Load shedding rejects excess work early so accepted work stays fast. [Google's SRE guidance](https://sre.google/sre-book/addressing-cascading-failures/) says it "drops some proportion of load by dropping traffic as the server nears overload conditions." Shed too late or too broadly and good requests are dropped.

The [cheapest design that meets the p99 target](https://cogore.com/blog/system-design-latency-optimization) wins, and fan-out reduction costs no extra load. To compare, build a design in the [sandbox](https://cogore.com/sandbox) with more or fewer parts per request and run both.

## Frequently asked questions

### Is a high p99 the same as the fan-out tail effect?

A high p99 measures one service. The fan-out effect happens when a request waits on N parallel calls: a rare per-call slow event, p, becomes a request-level event with probability 1 - (1 - p)^N, often far above p.

### What percentile counts as the tail?

There's no fixed line. p99 and p99.9 are common, and the right one depends on your fan-out through 1 - (1 - p)^N.

### Does adding more servers fix it?

Only when the tail comes from queueing on a saturated part. A fan-out that still waits on N calls gains nothing, and more shards can raise N.

## Run a fan-out board and watch p99 move

Now that you know what is tail latency amplification, count N first. Then cut fan-out, and budget retries and hedges against spare capacity. To see the tail move, build a design on a board, change how many parts a request waits on, rerun and compare.

[Play level 1](https://cogore.com/play/signal-01) first, or choose a world on the [level map](https://cogore.com/map).

## Sources

[What is tail latency? Why p99 spikes when averages look fine](https://clickhouse.com/resources/engineering/tail-latency) · [The Tail at Scale](https://www.barroso.org/publications/TheTailAtScale.pdf) · [p99 vs average latency](https://cogore.com/blog/p99-vs-average-latency) · [Request hedging | gRPC](https://grpc.io/docs/guides/request-hedging/) · [Retry | gRPC](https://grpc.io/docs/guides/retry/) · [Timeouts, retries and backoff with jitter](https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/) · [Addressing Cascading Failures](https://sre.google/sre-book/addressing-cascading-failures/)

Facts checked on 27 December 2026 against 7 sources.
