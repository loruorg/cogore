---
description: How do you do system design p99 latency optimization? Budget p99 per hop, keep every part below saturation, then add cache or hedging. Compare fixes by cost.
faq:
  - answer: P99 latency is the response time that 99% of requests finish within, so 1 in 100 requests is slower. It matters in system design because a user who makes many requests, or a request that fans out to many servers, meets that slow 1% far more often than the percentage suggests.
    question: What is p99 latency in system design?
  - answer: P99 matters more than average latency because an average hides the slow 1% of requests. A request that waits on 100 parallel calls, each slow 1% of the time, is slow about 63% of the time. The slow 1% therefore reaches users far more often than its share suggests.
    question: Why does p99 matter more than average latency?
  - answer: A cache does not always lower p99. It lowers p99 only when the miss rate falls below 1% or when it removes load from a saturated part. Above a 1% miss rate, p99 follows the miss path, which is the latency of requests that miss the cache.
    question: Does a cache always lower p99?
  - answer: Hedged requests are not safe for writes, so hedge idempotent reads only. A duplicated write can apply twice. A hedge sent to a saturated backend also adds load, and that extra load worsens the tail latency it was meant to cut.
    question: Are hedged requests safe for writes?
  - answer: You need enough requests that the slowest 1% holds more than a few samples. At 100 requests, p99 rests on one request. At 1,000, it rests on the 10 slowest. More samples make the p99 figure depend on more than one or two slow requests.
    question: How many requests do I need to measure p99?
image: /blog/system-design-latency-optimization/featured-f702e45b5a74.webp
image_alt: "Illustration for System design p99 latency optimization: A budget"
publishDate: "2026-11-08"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/system-design-latency-optimization#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q322202\",\"@type\":\"Thing\",\"description\":\"form of automatic memory management\",\"name\":\"Garbage collection\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Garbage_collection_(computer_science)\",\"https://www.wikidata.org/wiki/Q322202\",\"https://www.google.com/search?kgmid=/m/01z4f\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2913954\",\"@type\":\"Thing\",\"description\":\"measure used in statistics\",\"name\":\"Percentile\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Percentile\",\"https://www.wikidata.org/wiki/Q2913954\",\"https://www.google.com/search?kgmid=/m/01zr38\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-08\",\"description\":\"How do you do system design p99 latency optimization? Budget p99 per hop, keep every part below saturation, then add cache or hedging. Compare fixes by cost.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"P99 latency is the response time that 99% of requests finish within, so 1 in 100 requests is slower. It matters in system design because a user who makes many requests, or a request that fans out to many servers, meets that slow 1% far more often than the percentage suggests.\"},\"name\":\"What is p99 latency in system design?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"P99 matters more than average latency because an average hides the slow 1% of requests. A request that waits on 100 parallel calls, each slow 1% of the time, is slow about 63% of the time. The slow 1% therefore reaches users far more often than its share suggests.\"},\"name\":\"Why does p99 matter more than average latency?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A cache does not always lower p99. It lowers p99 only when the miss rate falls below 1% or when it removes load from a saturated part. Above a 1% miss rate, p99 follows the miss path, which is the latency of requests that miss the cache.\"},\"name\":\"Does a cache always lower p99?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Hedged requests are not safe for writes, so hedge idempotent reads only. A duplicated write can apply twice. A hedge sent to a saturated backend also adds load, and that extra load worsens the tail latency it was meant to cut.\"},\"name\":\"Are hedged requests safe for writes?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"You need enough requests that the slowest 1% holds more than a few samples. At 100 requests, p99 rests on one request. At 1,000, it rests on the 10 slowest. More samples make the p99 figure depend on more than one or two slow requests.\"},\"name\":\"How many requests do I need to measure p99?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q121746046\",\"@type\":\"Thing\",\"name\":\"OpenTelemetry\",\"sameAs\":[\"https://en.wikipedia.org/wiki/OpenTelemetry\",\"https://www.wikidata.org/wiki/Q121746046\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8803\",\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q28134000\",\"@type\":\"Thing\",\"description\":\"emergency technique used in information systems, especially web services, to avoid overloading the system\",\"name\":\"Load Shedding\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_Shedding\",\"https://www.wikidata.org/wiki/Q28134000\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q580427\",\"@type\":\"Thing\",\"description\":\"data structure for database query optimization at the expense of write and storage to maintain the index structure\",\"name\":\"Database index\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_index\",\"https://www.wikidata.org/wiki/Q580427\",\"https://www.google.com/search?kgmid=/m/05q990\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q52534999\",\"@type\":\"Thing\",\"description\":\"event monitoring and alerting software\",\"name\":\"Prometheus\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Prometheus_(software)\",\"https://www.wikidata.org/wiki/Q52534999\",\"https://www.google.com/search?kgmid=/g/11h0b6gwth\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q3884\",\"@type\":\"Organization\",\"description\":\"American multinational technology company\",\"name\":\"Amazon\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_(company)\",\"https://www.wikidata.org/wiki/Q3884\",\"https://www.google.com/search?kgmid=/m/0mgkg\"]}],\"name\":\"System design p99 latency optimization: A budget\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/0lAmyIWRvOoOPkelbiD7IJoHGb8IvCVC.webp\"},\"url\":\"https://cogore.com/blog/system-design-latency-optimization\"},{\"@id\":\"https://cogore.com/blog/system-design-latency-optimization#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q322202\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2913954\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Histograms and summaries | Prometheus\",\"url\":\"https://prometheus.io/docs/practices/histograms/\"},{\"@type\":\"CreativeWork\",\"name\":\"JEP 248: Make G1 the Default Garbage Collector\",\"url\":\"https://openjdk.org/jeps/248\"},{\"@type\":\"CreativeWork\",\"name\":\"A Guide to the Go Garbage Collector\",\"url\":\"https://go.dev/doc/gc-guide\"},{\"@type\":\"CreativeWork\",\"name\":\"Configuring provisioned concurrency for a function, AWS Lambda Developer Guide\",\"url\":\"https://docs.aws.amazon.com/lambda/latest/dg/provisioned-concurrency.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Improving startup performance with Lambda SnapStart, AWS Lambda Developer Guide\",\"url\":\"https://docs.aws.amazon.com/lambda/latest/dg/snapstart.html\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 6298: Computing TCP's Retransmission Timer\",\"url\":\"https://datatracker.ietf.org/doc/html/rfc6298\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-08\",\"description\":\"How do you do system design p99 latency optimization? Budget p99 per hop, keep every part below saturation, then add cache or hedging. Compare fixes by cost.\",\"headline\":\"System design p99 latency optimization: A budget\",\"image\":\"https://api.birchseek.com/m/0lAmyIWRvOoOPkelbiD7IJoHGb8IvCVC.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/system-design-latency-optimization#webpage\"},\"keywords\":[\"system design p99 latency optimization\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/system-design-latency-optimization#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q121746046\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8803\"},{\"@id\":\"https://www.wikidata.org/wiki/Q28134000\"},{\"@id\":\"https://www.wikidata.org/wiki/Q580427\"},{\"@id\":\"https://www.wikidata.org/wiki/Q52534999\"},{\"@id\":\"https://www.wikidata.org/wiki/Q3884\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2953},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - p99 latency
  - system design
  - load shedding
  - hedged requests
  - caching
  - histograms
title: "System design p99 latency optimization: A budget"
updatedDate: "2026-12-27"
---

**For system design p99 latency optimization, spend a p99 budget hop by hop, keep every part below saturation, cut or hedge tail sources, shed load in overload, and measure with histograms. Fix capacity and queueing first, then cache, hedging, and runtime tuning. Each fix adds a cost in USD/mo, priced at cogore.com/numbers, so pick the cheapest design that passes.**

When 2,000 req/s reach a database that answers 1,000 req/s, the extra 1,000 req/s wait in a queue that keeps growing. The median can look fine while p99 collapses.

If your dashboard shows that split, you need to work on p99. Afterward you'll be able to write a p99 budget for your own system, find the hop that overspends it, and pick the cheapest fix that still passes.

> **Key Takeaways**
> - If the cache miss rate is above 1%, p99 follows the miss path.
> - A request waiting on 100 parallel calls, each slow 1% of the time, is slow about 63% of the time (1 - 0.99^100).
> - Hedge only idempotent reads, and never against a saturated backend.
> - Merge histogram buckets across instances; averaged percentiles are wrong.

## How do you set a budget for system design p99 latency optimization?

A p99 latency budget gives each hop a slice of the end-to-end p99 target, and you check each hop's own p99 against its slice. With a 200 ms target, the edge, load balancer, app, cache and database slices must add up to no more than 200 ms.

Assume a 200 ms target at 2,000 req/s, split like this. Read each hop's real p99 from the [Cogore latency ladder](https://cogore.com/numbers) and change the design wherever a hop exceeds its slice.

```text
target p99:        200 ms at 2,000 req/s
edge:               20 ms
load balancer:      10 ms
app:                50 ms
cache:              10 ms
database:           80 ms
sum of slices:     170 ms
headroom:           30 ms
```

Percentiles don't add exactly, because every hop hitting its own p99 on the same request is rarer than 1%. The sum of per-hop p99 values is therefore a conservative planning number.

### Where the budget breaks

**A cache miss.** The hit path is 20 + 10 + 50 + 10 = 90 ms. The miss path adds the database: 90 + 80 = 170 ms.

With a 5% miss rate, 5% of requests take the miss path, so the 99th percentile sits there. With a miss rate under 1%, p99 stays on the hit path. A [cache](https://cogore.com/learn/caching) only protects p99 when it answers more than 99% of reads.

**A timeout, then a retry.** Suppose the database call times out at 80 ms and the app tries again. The request has spent 90 + 80 = 170 ms when the second attempt starts, and that attempt needs up to 80 ms more.

Only 30 ms remain, so the retry can't finish inside 200 ms. Send a retry only when the remaining budget covers a full attempt, and otherwise fail fast.

**A slow optional dependency.** Say a recommendations panel takes 300 ms. Without its own deadline, it spends the whole budget on content the page can live without. Give it a 30 ms deadline, funded by the headroom, and a fallback such as an empty panel.

The budget also points to the cheaper design that passes. Pick the lowest-priced database part in the price table on the [numbers page](https://cogore.com/numbers) whose ladder p99 fits the 80 ms slice. A faster, dearer part buys headroom you may not need.

## How do you measure p99 latency correctly?

Measure p99 by recording every request in a histogram, merging buckets across instances, and reading the 99th percentile from the merged data only when enough samples sit behind it.

1. **Record latency in histograms.** [Prometheus documentation](https://prometheus.io/docs/practices/histograms/) says "histograms expose bucketed observation counts and the calculation of quantiles from the buckets of a histogram happens on the server side using the histogram_quantile() function."

 A quantile is estimated inside a bucket, so wide buckets blur the answer. With a 200 ms target, put boundaries at 100, 150, 200 and 250 ms.

2. **Merge buckets, then compute the quantile.** Sum the bucket counts of all instances, then run `histogram_quantile` on the sum. Never average per-instance p99 values.

 If instance A serves 10 req/s at p99 100 ms and instance B serves 1,990 req/s at p99 900 ms, the average says 500 ms. The true p99 sits close to B's 900 ms.

3. **Check the sample count behind the number.** At 2,000 req/s, 1% is 20 req/s, so the fleet-wide p99 rests on 1,200 slow requests per minute. One instance at 10 req/s sees 600 requests per minute, so its p99 rests on 6.

 A p99.9 needs ten times the samples, which is 1 request per 100 seconds on that instance. Widen the window or pool instances until the count is large.

4. **Measure end to end and per hop.** Record the p99 the user sees at the edge. Then use traces: the [OpenTelemetry documentation on traces](https://opentelemetry.io/docs/concepts/signals/traces/) states that "Spans represent units of work or operations," and each span's start and end time gives one hop's duration.

5. **Find the hop that overspends.** Compute the p99 of each span name and subtract the slice you gave that hop in the budget. A positive result is the overspend.

 Success looks like per-hop p99 values that fit their slices and sum to no more than the end-to-end target.

```text
end-to-end p99   = measured at the edge, from merged buckets
per-hop p99      = p99 of each span name, from merged buckets
budget slice     = share of the target given to that hop
overspend        = per-hop p99 - budget slice
```

The hop with the largest positive overspend is the first one to tune.

## Why does p99 jump when utilization nears capacity?

P99 jumps near capacity because a part that is almost full has no spare time to clear a burst, so requests wait in line behind each other. End-to-end latency is the wait in queues plus the service time on the critical path. Service time stays flat, and queueing delay grows.

With 2,000 req/s arriving at a database that answers 1,000 req/s, the backlog grows every second:

```text
arrival rate      = 2,000 req/s
service capacity  = 1,000 req/s
backlog growth    = 2,000 - 1,000 = 1,000 requests per second
after 10 s        = 10,000 requests waiting
```

Each new request waits longer than the last. The median drifts up, and p99 goes first.

Little's Law says in-flight work equals arrival rate times time in the system (L = λ × W). Assume the database stalls for 5 seconds:

```text
in-flight = 2,000 req/s x 5 s = 10,000 requests
```

Each of those 10,000 requests holds a connection and a buffer in memory. The app server runs out of connections or memory before the database recovers, and the failure spreads to parts that were healthy.

The curve is steep well before 100%. For a single queue with random arrivals (the M/M/1 model) and an assumed 10 ms service time, the mean time in system is 10 ms / (1 - utilization):

```text
50% busy -> 20 ms
90% busy -> 100 ms
99% busy -> 1,000 ms
```

The tail is longer than these means. Headroom is therefore a p99 feature. A part at 50% absorbs a burst, and a part at 99% can't.

A cache helps only if it cuts the arrival rate at the saturated part. If the database is the bottleneck and the traffic is mostly writes, or the hit rate is low, the cache leaves the arrival rate where it was.

When reads dominate, compare a read replica against a cache using the USD/mo prices at cogore.com/numbers, and pick the cheaper design that keeps the saturated part under its capacity. Our [concept pages](https://cogore.com/learn) cover both options.

## How does fan-out hurt p99, and do hedged requests help?

Fan-out hurts p99 because a request that waits on N parallel calls is as slow as its slowest call, and hedged requests help only while the backend has spare capacity.

| Technique | What it buys | Cost | Safety rule | How it fails |
| --- | --- | --- | --- | --- |
| Hedged requests | Cuts the tail of one slow replica | Duplicate load | Idempotent reads only | Saturated backend: extra copies deepen the queue |
| Deadline propagation | Hops drop work nobody awaits | Plumbing in every hop | Pass remaining time, not a fixed timeout | A hop ignores it, or deadlines sit below the real p99 |

If each call is slow 1% of the time, a request that waits on N independent calls is slow with probability 1 - 0.99^N:

```text
N = 1:    1 - 0.99^1   = 1.0%
N = 10:   1 - 0.99^10  = 9.6%
N = 100:  1 - 0.99^100 = 63.4%
```

Dean and Barroso's ["The Tail at Scale"](https://cacm.acm.org/research/the-tail-at-scale/) (Communications of the ACM) works the same case.

Each server looks healthy on its own dashboard, yet most user requests are slow.

Hedging sends a second copy of a read to another replica when the first is late, and uses whichever answers first. The paper suggests waiting until the first request has been outstanding past the 95th-percentile expected latency.

Hedging doesn't help when the backend is saturated. If a database runs at 95% utilization, 5% more requests push it to about 99.75% (95 x 1.05), and the longer queue raises p99 for everyone.

Hedging also must not touch writes that aren't [idempotent](https://cogore.com/learn/idempotency): a hedged charge can bill twice.

Deadline propagation passes the remaining time budget downstream, so a hop that sees 0 ms left drops the work instead of finishing an answer nobody awaits. It fails when one hop ignores the deadline.

It also fails when you set deadlines below the real p99. With a 100 ms deadline and a true p99 of 140 ms, about 1% or more of good requests get rejected.

Hedging fits read-heavy fan-out over replicas with at least 5% headroom.

Deadline propagation fits deep call chains where timed-out work keeps burning CPU downstream.

## How does system design p99 latency optimization survive overload?

Protect p99 latency under overload by refusing some work early, so the work you accept still finishes quickly. Three tools do this, and each one bills a different party.

```text
offered load:        2,000 req/s
capacity:            1,000 req/s
shed:                2,000 - 1,000 = 1,000 req/s (50%)
admitted:            1,000 req/s, short queue, p99 stays low
no shedding:         the queue grows by 1,000 requests every second
retry multiplier:    1 original + 3 retries = up to 4x load
retry load:          2,000 x 4 = up to 8,000 req/s
```

**Load shedding** rejects some callers so admitted ones stay fast, and the dropped callers pay. With an unbounded queue, all 2,000 req/s wait and every request is late.

Choose who gets dropped: the lowest priority, the newest arrivals, or tenants over their quota. With no priorities, shedding drops paying traffic along with the rest.

**Backpressure** uses a bounded queue or a signal that tells the producer to slow down. Producers pay by waiting or failing fast. A token-bucket rate limit is the matching concept: it gives each caller a refill rate and a burst size, and it refuses work beyond both.

**Retry control** matters because retries add load at the moment capacity is lowest. If each failed call is retried 3 times, 2,000 req/s can become up to 8,000 req/s against a part that answers 1,000.

Use exponential backoff with jitter (random delay) so clients don't retry together, plus a retry budget that caps retries as a share of traffic. Without jitter, retries synchronize into waves.

A circuit-breaker stops calls to a failing dependency for a window, so callers fail fast instead of piling on. With a short window, it flaps open and closed and sends bursts at a dependency that is still recovering.

| Tool | Who pays | How it fails |
| --- | --- | --- |
| Load shedding | Dropped callers | No priorities, so paying traffic is dropped |
| Backpressure | Producers wait or fail | Queue bound set too high, so waits grow |
| Retry budget | Callers that exhaust it | No jitter, so retries synchronize |

The Cogore [concept index](https://cogore.com/learn) defines load-shedding, backpressure, circuit-breaker and token-bucket with simulator numbers. To test them together on a multi-stage design under failure, open the [Cogore challenges index](https://cogore.com/challenges).

## Which runtime and network pauses add to p99 latency?

Four sources outside your own code add pause time to p99: JVM collections, Go collections, Lambda cold starts and TCP retransmission timeouts.

1. JVM garbage collection. [JEP 248](https://openjdk.org/jeps/248) set out to "Make G1 the default garbage collector on 32- and 64-bit server configurations."

 Switching collectors targets pause time. It costs a migration and a load test, and it does nothing for a stall caused by your own lock.

2. Go garbage collection. [The Go GC guide](https://go.dev/doc/gc-guide) at go.dev still describes "stop-the-world" steps inside each collection cycle. Allocating less means fewer cycles, which costs code changes. It won't help when goroutines are waiting on a saturated database.

3. Lambda cold starts. AWS defines [provisioned concurrency](https://docs.aws.amazon.com/lambda/latest/dg/provisioned-concurrency.html) as "the number of pre-initialized execution environments that you want to allocate to your function." It "incurs additional charges", and a request above the configured number still meets a new environment.

 [Lambda SnapStart](https://docs.aws.amazon.com/lambda/latest/dg/snapstart.html) cuts startup "typically with no changes to your function code", but only on the runtimes the Lambda guide lists.

4. TCP retransmission. [RFC 6298](https://datatracker.ietf.org/doc/html/rfc6298) says that "if it is less than 1 second, then the RTO SHOULD be rounded up to 1 second." A loss that only the timer can recover therefore holds one request for at least 1 s. Hedging an idempotent read past that wait costs duplicate load.

Each fix shrinks one tail source and leaves the others. Re-read your p99 histogram after every change, and keep the fix only if the tail moved.

## Which system design p99 latency optimization should you try first?

In system design p99 latency optimization, the first fix to try is the one that removes queueing, because a waiting line adds more p99 than any other cause until the part has spare capacity.

| Fix | p99 effect | What it costs | Does not help when |
| --- | --- | --- | --- |
| Add headroom or shed load | Removes queueing delay | More vCPUs or servers; shed requests get errors | The slow part is service time, not waiting |
| Add a cache | Shortens the common path | A cache part and its memory | Traffic is write-heavy, or the miss rate stays above 1% |
| Hedge idempotent reads | Trims slow stragglers | Duplicate reads | The backend is saturated |
| Tune GC or cold starts | Removes pauses | Engineering time | Pauses aren't on the slowest hop |

If 2,000 req/s reach a part that answers 1,000 req/s, nothing else matters until that gap closes.

A cache comes second. It moves p99 only once misses fall below 1%, but it can still cut load at a saturated database, which makes it a capacity fix.

Hedging comes third because every duplicate read adds load. On a saturated backend it deepens the queue it was meant to dodge. Runtime tuning comes last, since pauses only set p99 after the queue is gone.

Price each added part in USD/mo before you pick. The cheaper design that still passes the target is the better one.

Build two designs in the [Cogore sandbox](https://cogore.com/sandbox), run both at 2,000 req/s, and compare p99 and cost on one board. To start with a single board, [play level 1](https://cogore.com/play/signal-01).

## Frequently asked questions

### What is p99 latency in system design?

P99 latency is the response time that 99% of requests finish within, so 1 in 100 requests is slower. A user who makes many requests, or a request that fans out to many servers, meets that slow 1% far more often than the percentage suggests.

### Why does p99 matter more than average latency?

An average hides the slow 1%. Once a request fans out to many calls, that slow 1% reaches most users, as the fan-out math shows.

### Does a cache always lower p99?

A cache lowers p99 only when the miss rate falls below 1% or when it removes load from a saturated part. Above that miss rate, p99 follows the miss path.

### Are hedged requests safe for writes?

Hedge idempotent reads only. A duplicated write can apply twice, and a hedge sent to a saturated backend adds load and worsens the tail.

### How many requests do I need to measure p99?

You need enough that the slowest 1% holds more than a few samples. At 100 requests, p99 rests on one request. At 1,000, it rests on the 10 slowest.

## Your next steps for p99 latency

**Today:** Pick one request path and write its p99 budget. Split the target across the hops, using the latency figures at cogore.com/numbers, and check that the slices add up.

**This week:** Move from averages to histograms and per-hop traces. Find the hop whose p99 is over its slice and fix that one first.

**This month:** Add headroom on the parts that run hot. Set a retry budget with jittered backoff, and add load shedding where the budget still breaks, so the work you accept finishes in time.

To practice before you change production, [play Cogore's first level](https://cogore.com/play/signal-01) in the browser. Change one part, run it again, and read the p99 difference.

## Sources

[Histograms and summaries | Prometheus](https://prometheus.io/docs/practices/histograms/) · [JEP 248: Make G1 the Default Garbage Collector](https://openjdk.org/jeps/248) · [A Guide to the Go Garbage Collector](https://go.dev/doc/gc-guide) · [Configuring provisioned concurrency for a function, AWS…](https://docs.aws.amazon.com/lambda/latest/dg/provisioned-concurrency.html) · [Improving startup performance with Lambda SnapStart, AWS…](https://docs.aws.amazon.com/lambda/latest/dg/snapstart.html) · [RFC 6298: Computing TCP's Retransmission Timer](https://datatracker.ietf.org/doc/html/rfc6298)

Facts checked on 5 November 2026 against 6 sources.
