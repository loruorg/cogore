---
description: What is a hot partition? One partition gets far more traffic than its peers, so its node saturates while others idle. Learn the 5 causes and pick a fix.
faq:
  - answer: "DynamoDB adaptive capacity fixes a hot partition only partly. It is automatic, with nothing to enable, and it moves busy items onto partitions of their own. It can't divide a single item, so one very hot item still tops out at the per-partition maximum of 3,000 RCUs or 1,000 WCUs."
    question: Does DynamoDB adaptive capacity fix a hot partition by itself?
  - answer: "Kafka can have a hot partition, because the producer chooses each record's partition, and a key-based choice sends all records with one key to the same partition. If one key carries most records, adding more partitions won't move that key's load."
    question: Can Kafka have a hot partition?
  - answer: "A single DynamoDB partition tops out at 3,000 RCUs or 1,000 WCUs. Adaptive capacity is automatic, with nothing to enable, and it moves busy items onto partitions of their own, but it can't divide a single item, so one very hot item still reaches that per-partition maximum."
    question: What is the maximum throughput of a single DynamoDB partition?
image: /blog/hot-partition/featured-e6d8d5a24381.webp
image_alt: Illustration for What is a hot partition and how do you fix it?
publishDate: "2026-12-27"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/hot-partition#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q15731832\",\"@type\":\"Thing\",\"description\":\"cloud database provided as a service\",\"name\":\"Amazon DynamoDB\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_DynamoDB\",\"https://www.wikidata.org/wiki/Q15731832\",\"https://www.google.com/search?kgmid=/m/0h_bxxk\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-27\",\"description\":\"What is a hot partition? One partition gets far more traffic than its peers, so its node saturates while others idle. Learn the 5 causes and pick a fix.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"DynamoDB adaptive capacity fixes a hot partition only partly. It is automatic, with nothing to enable, and it moves busy items onto partitions of their own. It can't divide a single item, so one very hot item still tops out at the per-partition maximum of 3,000 RCUs or 1,000 WCUs.\"},\"name\":\"Does DynamoDB adaptive capacity fix a hot partition by itself?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Kafka can have a hot partition, because the producer chooses each record's partition, and a key-based choice sends all records with one key to the same partition. If one key carries most records, adding more partitions won't move that key's load.\"},\"name\":\"Can Kafka have a hot partition?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A single DynamoDB partition tops out at 3,000 RCUs or 1,000 WCUs. Adaptive capacity is automatic, with nothing to enable, and it moves busy items onto partitions of their own, but it can't divide a single item, so one very hot item still reaches that per-partition maximum.\"},\"name\":\"What is the maximum throughput of a single DynamoDB partition?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1383412\",\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q183427\",\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\",\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]}],\"name\":\"What is a hot partition and how do you fix it?\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/n1nnRU-IkReZ-W52366SZWhQzwcxNQiy.webp\"},\"url\":\"https://cogore.com/blog/hot-partition\"},{\"@id\":\"https://cogore.com/blog/hot-partition#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q15731832\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"What is a DynamoDB Hot Partition? Definition \\u0026 FAQs | ScyllaDB\",\"url\":\"https://www.scylladb.com/glossary/dynamodb-hot-partition/\"},{\"@type\":\"CreativeWork\",\"name\":\"Mitigate hot partitions in Azure Blob Storage - Azure Storage\",\"url\":\"https://learn.microsoft.com/en-us/azure/storage/blobs/storage-performance-mitigate-hot-partitions\"},{\"@type\":\"CreativeWork\",\"name\":\"Scaling DynamoDB: How partitions, hot keys, and split for heat impact performance\",\"url\":\"https://aws.amazon.com/blogs/database/part-3-scaling-dynamodb-how-partitions-hot-keys-and-split-for-heat-impact-performance/\"},{\"@type\":\"CreativeWork\",\"name\":\"Designing partition keys to distribute your workload evenly - Amazon DynamoDB\",\"url\":\"https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/bp-partition-key-design.html\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-27\",\"description\":\"What is a hot partition? One partition gets far more traffic than its peers, so its node saturates while others idle. Learn the 5 causes and pick a fix.\",\"headline\":\"What is a hot partition and how do you fix it?\",\"image\":\"https://api.birchseek.com/m/n1nnRU-IkReZ-W52366SZWhQzwcxNQiy.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/hot-partition#webpage\"},\"keywords\":[\"what is a hot partition\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/hot-partition#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1383412\"},{\"@id\":\"https://www.wikidata.org/wiki/Q183427\"},{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1597},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - hot partition
  - partitioning
  - hot key
  - database scaling
  - dynamodb
  - system design
title: What is a hot partition and how do you fix it?
updatedDate: "2026-12-27"
---

**What is a hot partition? One partition gets far more traffic than its peers, so its node saturates while the others sit idle. [ScyllaDB's glossary](https://www.scylladb.com/glossary/dynamodb-hot-partition/) explains that each partition can serve only so much, so the busiest one caps the whole cluster. Adding nodes rarely helps, because the new capacity lands on partitions that were never the problem.**

02:47. Table-level metrics look healthy, yet a few keys return throttling errors and p99 sits far above the median. Averages hide a hot partition, because the busy partition throttles while the rest of the table has headroom.

> **Key Takeaways**
> - A single item can't be split, so adding partitions or nodes never raises that item's ceiling.
> - Client retries add load to the partition that is already failing.
> - Every fix gives something up: stale reads, read fan-out or lost range scans.
> - Fixing only the hot key usually costs less than adding capacity to every node.

## What is a hot partition, and why can't more nodes fix it?

A hot partition is a partition that receives far more requests or data than its peers, and more nodes can't fix it because the hot key still maps to that one partition. Each partition has a fixed throughput limit, so the busiest one caps what the cluster can serve for that key.

![Illustration for What is a hot partition, and why can't more nodes fix it?](/blog/hot-partition/image-1-fcc855dbf3f6.webp)

Assume ten equal partitions that each serve at most 1,000 writes/s, for a nominal ceiling of 10,000 writes/s. One key sends 2,000 writes/s to one partition, and the other 9 get 400 writes/s each.

```text
Hot partition: 2,000 writes/s demanded, 1,000 writes/s limit
Served: 1,000 writes/s. Rejected: 1,000 writes/s
Hot key error rate: 1,000 / 2,000 = 50%
Other 9 partitions: 9 x 400 = 3,600 writes/s
Total demand: 2,000 + 3,600 = 5,600 writes/s (nominal 10,000)
Workload error rate: 1,000 / 5,600 = 17.9%
One retry per rejected write: 2,000 + 1,000 = 3,000 writes/s attempted
```

The other 9 partitions have 600 writes/s of spare room each, and none of it reaches the hot key. [ScyllaDB's glossary](https://www.scylladb.com/glossary/dynamodb-hot-partition/) says a partition that exceeds its allocated throughput "can lead to throttling, degraded performance, and increased latency."

More partitions don't change the key's ceiling either. The key still hashes to one partition, and a single key can't be split across several. The [partitioning concept page](https://cogore.com/learn/partitioning) shows how keys map to partitions.

Retries make the overload worse. If each rejected write is retried once, the hot partition faces up to 3,000 writes/s against its 1,000 writes/s limit.

## Which five causes overload a single partition?

Five causes overload a single partition: a hot key, a monotonic key under range partitioning, a skewed tenant, time-correlated demand, and too few distinct keys for the hash to spread.

1. A hot key. Every request for one key maps to one partition, and one item can't be split. [ScyllaDB's glossary](https://www.scylladb.com/glossary/dynamodb-hot-partition/) says hot partitions come from uneven access patterns, "such as frequently querying the same partition key." Signature: throttling on one key while table-level metrics look fine. The [hot key fixes article](https://cogore.com/blog/hot-key-problem-solution) covers this case in depth.
2. A monotonic key under range partitioning. Range partitioning keeps neighboring keys together, and a timestamp or sequence number always sorts after every older key, so it lands in the last range. Write 5,000 orders/s keyed by timestamp, and all 5,000 hit one range. Signature: one partition takes every write while older ranges go quiet.
3. A skewed tenant. With tenant ID as the key, all of a tenant's traffic lands in one partition, and a tenant 100 times larger sends 100 times the load. Signature: one tenant ID dominates the per-partition request rate.
4. Time-correlated demand. A few keys peak in the same minute, such as a sale item or a 09:00 job, so the partitions holding them spike together. Signature: skew that appears at set times and vanishes afterward.
5. Too few distinct keys. A hash spreads keys evenly, but 8 distinct values can occupy at most 8 partitions. On a table with 32 partitions, at least 24 stay empty. Signature: empty partitions sit next to partitions that carry several keys.

## How do you detect a hot partition?

You detect a hot partition by comparing each partition's request rate with the median partition's and checking whether errors pile up on a few keys. Four signals work on any engine:

- Skew ratio: divide the hottest partition's request rate by the median partition's. A ratio near 1 means an even spread.
- Throttling on a few keys: errors hit a handful of keys while table-level metrics look fine.
- p99 far above the median: requests to the hot partition queue, so the tail stretches while the median stays flat.
- Steady concentration: the same key range stays on top minute after minute.

With 10 partitions at a median of 500 req/s and the hottest at 4,000 req/s, the skew ratio is 8. [Microsoft Learn](https://learn.microsoft.com/en-us/azure/storage/blobs/storage-performance-mitigate-hot-partitions) describes the same shape for Azure Blob Storage: "When traffic concentrates on a single partition, that partition can become a bottleneck."

In your metrics, a hot partition shows up as steady, concentrated load on one key range. Two look-alikes show different metrics. A hot spot is the broader term for any busy component, such as a CPU, a lock or a link, and it may not follow a key at all.

A retry storm grows after failures and falls once errors stop. If traffic climbs right after the first errors, look at [backpressure](https://cogore.com/learn/backpressure) and a [circuit breaker](https://cogore.com/learn/circuit-breaker) before you touch the key design.

## Which fix matches which cause?

Each fix matches one cause, so pick by symptom and accept the cost in the table.

| Fix | Cost | Failure mode | Fits which cause |
| --- | --- | --- | --- |
| Cache | Memory, invalidation | Stampede on expiry | Read-heavy hot key |
| Read replicas | Extra nodes | Stale reads | Read-heavy hot key |
| Salting | Key suffix logic | Read fan-out of N, lost single-key atomicity | Write-heavy hot key |
| Hash or composite keys | Key redesign | Lost range scans | Monotonic key, skewed tenant |
| Pre-splitting | Planning up front | Guessed boundaries drift | Monotonic key, hot range |
| Auto-splitting | None to run | No help for one item | Hot range, varied keys |
| Buffering and batching writes | Added write latency | Buffered writes lost on a crash | Write-heavy hot key |

A [cache](https://cogore.com/learn/caching) or [read replicas](https://cogore.com/learn/read-replicas) copy reads, so they do nothing for writes.

- Read-heavy hot key: start with a cache. Avoid salting, which turns every read into N reads.
- Write-heavy hot key: start with buffering and batching. Avoid replicas, because they copy reads only.
- Hot range: start with a hash or composite key. Avoid adding nodes, since the range still sorts into one partition.
- Skewed tenant: start with a tenant plus suffix key for the one big tenant. Avoid a hash-only key if that tenant needs range scans.

Automatic splitting helps when heat spans many keys, such as a hot range or an item collection with varied sort keys. The [AWS Database Blog](https://aws.amazon.com/blogs/database/part-3-scaling-dynamodb-how-partitions-hot-keys-and-split-for-heat-impact-performance/) title calls DynamoDB's response "split for heat".

A splitter can't divide one item. It also can't help an ever-increasing sort key under one partition key, because each new write still lands in the newest slice.

Cap client retries with exponential backoff and jitter, so they stop piling onto the failing partition.

## Which design is cheapest and still passes?

The cheapest design that passes is the one that fixes only the hot key. All three designs below face the same targets: one key sends 2,000 writes/s, each partition serves 1,000 writes/s, there are 10 nodes, and p99 must stay low.

- Over-provision every partition. Each of the 10 nodes must carry 2,000 writes/s, roughly twice the capacity, for one key's sake. No partition queues, so p99 stays low, but nine nodes pay for load they never see.
- Cache the hot key. The cost is a small memory tier. It passes only if the key is read-heavy, because every write to a write-heavy key still lands on one partition.
- Salt the key. With 4 suffixes, each partition takes 500 writes/s, under its 1,000 limit, with no new nodes. Each read now fans out to 4 keys, so p99 follows the slowest of the 4.

For a write-heavy key, salting is the cheaper design that passes. You can try all three on a board in the Partitions chapter of the [core path on the level map](https://cogore.com/map).

## Frequently asked questions

### Does DynamoDB adaptive capacity fix a hot partition by itself?

Partly. It can't divide a single item, so one very hot item still tops out at the per-partition maximum of 3,000 RCUs or 1,000 WCUs.

### Can Kafka have a hot partition?

Yes. If one key carries most records, adding partitions won't move that key's load.

### Does adding nodes fix a hot partition?

No. The hot key still maps to one partition, so new nodes add capacity that the key never reaches.

## Break a partition on the board, then fix it

Build a small board, send most requests to one key, and watch that part glow hot while the rest idle. Then pick the cheapest fix that meets your targets and compare it with the costlier ones. [Play level 1](https://cogore.com/play/signal-01) to start fixing what breaks on the board.

## Sources

[What is a DynamoDB Hot Partition? Definition & FAQs |…](https://www.scylladb.com/glossary/dynamodb-hot-partition/) · [Mitigate hot partitions in Azure Blob Storage - Azure…](https://learn.microsoft.com/en-us/azure/storage/blobs/storage-performance-mitigate-hot-partitions) · [Scaling DynamoDB: How partitions, hot keys, and split for…](https://aws.amazon.com/blogs/database/part-3-scaling-dynamodb-how-partitions-hot-keys-and-split-for-heat-impact-performance/) · [Designing partition keys to distribute your workload evenly…](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/bp-partition-key-design.html)

Facts checked on 24 December 2026 against 4 sources.
