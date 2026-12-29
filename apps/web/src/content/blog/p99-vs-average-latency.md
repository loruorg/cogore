---
description: "p99 latency vs average latency: which one? Use p99 for SLOs and alerts, the average for capacity. Learn why p99s can't be averaged and try it in a sandbox."
faq:
  - answer: "The average can be higher than p99 when under 1% of requests are extremely slow. Take 995 requests at 1 ms and 5 at 10,000 ms: the mean is 50,995 / 1,000, about 51 ms, while p99 is 1 ms."
    question: Can the average latency be higher than p99?
  - answer: "p50 is the same as the median: half of requests finish faster than that time and half finish slower. A few slow outliers barely move it, unlike the mean. With 995 requests at 1 ms and 5 at 10,000 ms, the median is 1 ms while the mean is about 51 ms."
    question: Is p50 the same as the median?
  - answer: p99.9 is the time that 99.9% of requests meet, so 1 request in 1,000 is slower than that. You need it at high traffic or with fan-out, because getting 10 tail samples takes 1,000 requests at p99 but 10,000 requests at p99.9.
    question: What is p99.9 and when do you need it?
image: /blog/p99-vs-average-latency/featured-1950d21e36d8.webp
image_alt: Illustration for How to pick p99 or average latency for an SLO
publishDate: "2026-12-10"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/p99-vs-average-latency#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q202785\",\"@type\":\"Thing\",\"description\":\"the central tendency. middle or typical number of a list of numbers, including mean, median and mode\",\"name\":\"Average\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Average\",\"https://www.wikidata.org/wiki/Q202785\",\"https://www.google.com/search?kgmid=/m/0gcpt\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2913954\",\"@type\":\"Thing\",\"description\":\"measure used in statistics\",\"name\":\"Percentile\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Percentile\",\"https://www.wikidata.org/wiki/Q2913954\",\"https://www.google.com/search?kgmid=/m/01zr38\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-10\",\"description\":\"p99 latency vs average latency: which one? Use p99 for SLOs and alerts, the average for capacity. Learn why p99s can't be averaged and try it in a sandbox.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"The average can be higher than p99 when under 1% of requests are extremely slow. Take 995 requests at 1 ms and 5 at 10,000 ms: the mean is 50,995 / 1,000, about 51 ms, while p99 is 1 ms.\"},\"name\":\"Can the average latency be higher than p99?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"p50 is the same as the median: half of requests finish faster than that time and half finish slower. A few slow outliers barely move it, unlike the mean. With 995 requests at 1 ms and 5 at 10,000 ms, the median is 1 ms while the mean is about 51 ms.\"},\"name\":\"Is p50 the same as the median?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"p99.9 is the time that 99.9% of requests meet, so 1 request in 1,000 is slower than that. You need it at high traffic or with fan-out, because getting 10 tail samples takes 1,000 requests at p99 but 10,000 requests at p99.9.\"},\"name\":\"What is p99.9 and when do you need it?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q226995\",\"@type\":\"Thing\",\"description\":\"middle quantile of a data set or probability distribution\",\"name\":\"Median\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Median\",\"https://www.wikidata.org/wiki/Q226995\",\"https://www.google.com/search?kgmid=/m/04rkg\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q3480069\",\"@type\":\"Thing\",\"description\":\"key element of a service-level agreement\",\"name\":\"Service-level objective\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Service-level_objective\",\"https://www.wikidata.org/wiki/Q3480069\",\"https://www.google.com/search?kgmid=/m/041jvf\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q322202\",\"@type\":\"Thing\",\"description\":\"form of automatic memory management\",\"name\":\"Garbage collection\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Garbage_collection_(computer_science)\",\"https://www.wikidata.org/wiki/Q322202\",\"https://www.google.com/search?kgmid=/m/01z4f\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q121746046\",\"@type\":\"Thing\",\"name\":\"OpenTelemetry\",\"sameAs\":[\"https://en.wikipedia.org/wiki/OpenTelemetry\",\"https://www.wikidata.org/wiki/Q121746046\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q27825826\",\"@type\":\"Thing\",\"description\":\"open-source Column-oriented DBMS (columnar database management system) for online analytical processing (OLAP)\",\"name\":\"ClickHouse\",\"sameAs\":[\"https://en.wikipedia.org/wiki/ClickHouse\",\"https://www.wikidata.org/wiki/Q27825826\",\"https://www.google.com/search?kgmid=/g/11c1x3wdfw\"]}],\"name\":\"How to pick p99 or average latency for an SLO\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/bYDbcBXP1k8UE664_gW-ygMWmgEPaX5i.webp\"},\"url\":\"https://cogore.com/blog/p99-vs-average-latency\"},{\"@id\":\"https://cogore.com/blog/p99-vs-average-latency#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q202785\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2913954\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Percentiles vs averages: why your latency dashboard lies\",\"url\":\"https://clickhouse.com/resources/engineering/percentiles-vs-averages\"},{\"@type\":\"CreativeWork\",\"name\":\"The Tail at Scale, Communications of the ACM\",\"url\":\"https://cacm.acm.org/research/the-tail-at-scale/\"},{\"@type\":\"CreativeWork\",\"name\":\"Metrics Data Model | OpenTelemetry\",\"url\":\"https://opentelemetry.io/docs/specs/otel/metrics/data-model/\"},{\"@type\":\"CreativeWork\",\"name\":\"Cogore: learn system design by playing\",\"url\":\"https://cogore.com/\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-10\",\"description\":\"p99 latency vs average latency: which one? Use p99 for SLOs and alerts, the average for capacity. Learn why p99s can't be averaged and try it in a sandbox.\",\"headline\":\"How to pick p99 or average latency for an SLO\",\"image\":\"https://api.birchseek.com/m/bYDbcBXP1k8UE664_gW-ygMWmgEPaX5i.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/p99-vs-average-latency#webpage\"},\"keywords\":[\"p99 latency vs average latency\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/p99-vs-average-latency#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q226995\"},{\"@id\":\"https://www.wikidata.org/wiki/Q3480069\"},{\"@id\":\"https://www.wikidata.org/wiki/Q322202\"},{\"@id\":\"https://www.wikidata.org/wiki/Q121746046\"},{\"@id\":\"https://www.wikidata.org/wiki/Q27825826\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1887},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - latency
  - p99
  - percentiles
  - slo
  - tail latency
  - histograms
title: How to pick p99 or average latency for an SLO
updatedDate: "2026-12-27"
---

**For p99 latency vs average latency, the average latency is total time divided by request count, and [p99 latency](https://clickhouse.com/resources/engineering/percentiles-vs-averages) is the time that 99% of requests meet or beat. A small slow tail hides in the average and shows in p99. Use p99 for SLOs and alerts and the average for capacity and throughput trends. Never average p99s across hosts: merge histograms, then compute the percentile.**

This is for anyone who has watched a healthy mean sit next to angry users.

After reading, you'll be able to compute both numbers from one set of request times, explain why p99s can't be averaged, and pick the right one for an SLO or an alert.

> **Key Takeaways**
> - With 100 requests, p99 is the 99th value in sorted order, so a single request decides it.
> - With 100 parallel calls per page, each slow 1% of the time, 1 - 0.99^100 is about 63% of pages hitting at least one slow call.
> - A p95 of 40 ms can sit beside 1.5% of requests waiting 3,000 ms.
> - At 1,000 requests, p99 rests on the slowest 10 values.

## p99 latency vs average latency: what does one dataset show?

One dataset can show a healthy mean and a 3,000 ms p99 at the same time. The mean blends a small slow tail into the fast requests, while p99 reads one position in the sorted list.

![Illustration for p99 latency vs average latency: what does one dataset show?](/blog/p99-vs-average-latency/image-1-e23324120f2f.webp)

| Metric | How it is read | What it shows | What it hides |
| --- | --- | --- | --- |
| Mean | Total time divided by request count | Work per request, good for capacity trends | A slow tail, diluted by fast requests |
| Median (p50) | Middle value after sorting | The typical request | Everything in the slower half |
| p95 | Value 95% of the way along | Early warning of a growing tail | A slow group smaller than 5% |
| p99 | Value 99% of the way along | What 1 request in 100 waits | A slow group smaller than 1% |

Take 1,000 requests: 985 finish in 40 ms and 15 take 3,000 ms. Sort them fastest to slowest, then read positions.

```text
985 x 40 ms    = 39,400 ms
15 x 3,000 ms  = 45,000 ms
total          = 84,400 ms
mean           = 84,400 / 1,000 = 84.4 ms
median         = positions 500 and 501 = 40 ms
p95            = position ceil(0.95 x 1,000) = 950 -> 40 ms
p99            = position ceil(0.99 x 1,000) = 990 -> 3,000 ms
```

Positions 986 to 1,000 hold the 3,000 ms group, so position 990 lands inside it. The mean of 84.4 ms looks healthy while 1.5% of requests wait 3 s. The p95 reads 40 ms, so it doesn't see the tail at all.

[A ClickHouse explainer](https://clickhouse.com/resources/engineering/percentiles-vs-averages) defines it this way: "p99 is the response time that 99% of requests beat and the slowest 1% exceed." That makes p99 a threshold. The worst case is the maximum, and that's a different number.

The fast 99% still count: they set where the threshold falls.

Sample size decides whether p99 means anything. The top 1% of N requests is N/100 requests. Over 100 requests, p99 rests on the slowest 1 or 2 data points, while 5,000 requests leave about 50 in the tail.

A tail under 1% can also vanish. If only 9 of the 1,000 requests were slow, position 990 would still hold 40 ms, and p99 would read 40 ms.

For the base idea, see Cogore's [concept page on latency](https://cogore.com/learn/latency).

## Why does the slow tail grow while the mean looks fine?

The slow tail grows because a part that answers a fixed number of req/s builds a queue as soon as arrivals pass that rate. The requests at the back of the queue wait longest.

Take a part that answers 1,000 req/s:

```text
capacity        = 1,000 req/s
burst arrivals  = 1,200 req/s for 1 s
queue after 1 s = 1,200 - 1,000 = 200 requests
last one waits  = 200 / 1,000 = 0.2 s = 200 ms before service
```

A mean over a minute spreads that wait across about 60,000 requests, so it barely moves. Once bursts repeat often enough that more than 1% of requests wait, p99 lands on the wait.

This model's simplified, and it doesn't give a fixed ratio between mean and p99.

Common stalls that feed the tail:

- GC pauses
- Cold caches
- Locks

Each one stalls a part for a short time. Queueing turns a short stall into a visible tail, because arrivals keep coming while the part's stuck.

[The Tail at Scale paper](https://cacm.acm.org/research/the-tail-at-scale/) (Communications of the ACM, 2013) lists queueing among the sources of latency variability: it names "multiple layers of queueing in intermediate servers and network switches".

A Cogore level turns this into a pass or fail check.

| Fix | Effect on p99 | Cost | How it backfires |
|---|---|---|---|
| Timeout | Caps the wait | Free to add | Slow requests become errors |
| Retry | Recovers transient failures | Extra load on the part | A retry storm adds load and worsens the tail |
| Load shedding | Keeps the queue short | Some requests dropped | Drops requests you wanted served |
| Cache | Removes load | Adds USD/mo | No help on misses |
| Second part | Adds capacity | Adds USD/mo and a hop | Extra hop adds latency |

Per-part latency and USD/mo figures are published on [Cogore's numbers page](https://cogore.com/numbers).

Build this board in the [sandbox](https://cogore.com/sandbox) and run it to see which fix passes the target at the lowest cost.

## How does fan-out turn a 1% tail into a common slowdown?

A user request that calls N backends in parallel is slow whenever any one call is slow, so a 1% tail at each backend reaches far more than 1% of users. If each call is slow 1% of the time and the calls are independent, the chance that all N calls are fast is 0.99^N.

```text
P(at least one slow call) = 1 - 0.99^N
N = 10:  1 - 0.904 = 9.6%
N = 50:  1 - 0.605 = 39.5%
N = 100: 1 - 0.366 = 63.4%
```

[The Tail at Scale](https://cacm.acm.org/research/the-tail-at-scale/) (Communications of the ACM, 2013) makes the same argument. Its example is a system where each server typically answers in 10 ms but has a 99th-percentile latency of one second.

The paper states: "If a user request must collect responses from 100 such servers in parallel, then 63% of user requests will take more than one second." That matches the 63.4% in the calculation.

Each extra service boundary adds a call and its own tail. The [monolith vs microservices comparison](https://cogore.com/vs/monolith-vs-microservices) measures that latency price.

Two levers cut the slow share:

- Make fewer parallel calls per user request.
- Shrink the tail at each backend.

Both have a price: you're taking on the complexity of splitting the work differently.

## Why can't you average percentiles from different hosts?

You can't average percentiles from different hosts because a percentile is a position in one sorted list of requests. The positions inside two small lists don't tell you the position inside the combined list. Take two hosts:

```text
Host A: 900 requests, all at 100 ms           -> p99 = 100 ms
Host B: 100 requests, 90 at 50 ms, 10 at 2,000 ms -> p99 = 2,000 ms

Simple average of p99s: (100 + 2,000) / 2 = 1,050 ms
Traffic-weighted:       (900 x 100 + 100 x 2,000) / 1,000 = 290 ms
True combined p99:      sort all 1,000 requests.
                        90 at 50 ms + 900 at 100 ms = 990 requests at 100 ms or less.
                        Position 990 = 100 ms
```

The three methods give three answers, and only the full sort is right.

Now give B 11 slow requests instead of 10. Only 989 requests are at 100 ms or less, so position 990 is a 2,000 ms request and the true p99 becomes 2,000 ms. One request moved the answer by 1,900 ms, and no average of the two p99s could have predicted it.

The same holds across time windows: five-minute p99s can't be averaged into an hourly p99.

The fix is to store counts instead of percentiles. Merge the histograms (or mergeable sketches) from every host and window, then compute the percentile once.

Accuracy depends on your bucket layout.

[The OpenTelemetry metrics data model](https://opentelemetry.io/docs/specs/otel/metrics/data-model/) defines both explicit-bucket histograms and exponential histograms for the same job.

## p99 latency vs average latency: which should an SLO use?

An SLO on the user-facing path should use a high percentile such as p99, and the average belongs on the capacity dashboard. Latency has a long right tail, so [percentiles describe it better than an average](https://clickhouse.com/resources/engineering/percentiles-vs-averages).

| | Mean | p95 | p99 |
| --- | --- | --- | --- |
| Best use | Capacity and throughput trends | Calmer alerting | SLO on the user-facing path |
| Example reading | 84 ms | 40 ms | 3,000 ms |
| Weakness | Hides the tail | Misses a 1.5% tail | Noisy at low traffic |

The mean sizes capacity. In-flight requests equal arrival rate times mean latency, so 1,000 req/s x 0.0844 s is about 84 requests in flight. That number sizes workers and connections, but it doesn't say anything about the 1.5% of requests that took 3,000 ms.

The p95 is calmer and easier to alert on, which suits services with modest traffic where a small tail is acceptable. In the worked example it reads 40 ms and misses that 1.5% entirely.

The p99 catches the tail, and it gets noisy when traffic is low. Over 100 requests per window it rests on 1 or 2 requests, so use a longer window or more traffic before paging on it.

Alert on the SLO window rather than on single data points.

The target itself comes from what users need, stated at a req/s, the way a Cogore level states its p99 target.

## Frequently asked questions

### Can the average latency be higher than p99?

The average can exceed p99 when under 1% of requests are extremely slow. Take 995 requests at 1 ms and 5 at 10,000 ms: the mean is 50,995 / 1,000, about 51 ms, while p99 is 1 ms.

### Is p50 the same as the median?

p50 is the median: half of requests finish faster and half slower. A few slow outliers barely move it, unlike the mean.

### What is p99.9 and when do you need it?

Getting 10 tail samples takes 1,000 requests at p99 but 10,000 at p99.9, so use it at high traffic or with fan-out.

## Fail a latency target on purpose, then fix it

Open a board, read the p99 target and the req/s it must hold, and run a design whose mean looks healthy. If it misses, fix it, then compare what the fix costs in USD/mo.

[Cogore](https://cogore.com/) is free, and play starts with no account.

To pick a chapter instead, use the [level map](https://cogore.com/map).

## Sources

[Percentiles vs averages: why your latency dashboard lies](https://clickhouse.com/resources/engineering/percentiles-vs-averages) · [The Tail at Scale, Communications of the ACM](https://cacm.acm.org/research/the-tail-at-scale/) · [Metrics Data Model | OpenTelemetry](https://opentelemetry.io/docs/specs/otel/metrics/data-model/) · [Cogore: learn system design by playing](https://cogore.com/)

Facts checked on 7 December 2026 against 4 sources.
