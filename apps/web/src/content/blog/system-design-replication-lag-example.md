---
description: What does a system design replication lag example look like? A replica applying 1,000 writes/s against 1,200 falls 12 s behind. Learn the math and fixes.
faq:
  - answer: An example is a user who saves a profile change on the primary and sees the old profile, because the next page load is served by a replica that has not yet applied that commit. The write was not lost. The replica was behind, and the gap closes only if the replica applies changes faster than new writes arrive.
    question: What is an example of replication lag in a system design interview?
  - answer: "Synchronous replication shrinks the gap by making the commit wait. PostgreSQL's documentation says each commit \"will wait until confirmation is received that the commit has been written to the write-ahead log on disk of both the primary and standby server.\" Every write pays that wait, and if the standby is unreachable, commits wait on it."
    question: Can replication lag be zero, and does synchronous replication remove it?
  - answer: The acceptable lag is whatever the stale-read limit on your board allows, and no universal value exists. If the limit is shorter than 12 s, a replica applying 1,000 writes/s against 1,200 writes/s arriving fails that limit after 60 s. Alert when lag crosses that limit or keeps rising.
    question: How much replication lag is acceptable?
  - answer: Lag keeps growing because writes arrive faster than the replica applies them. At 1,200 writes/s in and 1,000 writes/s applied, 200 writes join the queue each second, so 60 s leaves 12,000 behind. A bigger replica or fewer writes per replica turns that difference negative.
    question: Why does replication lag keep growing instead of settling?
image: /blog/system-design-replication-lag-example/featured-1dd62db92dea.webp
image_alt: "Illustration for System design replication lag example: Stale reads"
publishDate: "2026-11-13"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/system-design-replication-lag-example#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\",\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-13\",\"description\":\"What does a system design replication lag example look like? A replica applying 1,000 writes/s against 1,200 falls 12 s behind. Learn the math and fixes.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"An example is a user who saves a profile change on the primary and sees the old profile, because the next page load is served by a replica that has not yet applied that commit. The write was not lost. The replica was behind, and the gap closes only if the replica applies changes faster than new writes arrive.\"},\"name\":\"What is an example of replication lag in a system design interview?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Synchronous replication shrinks the gap by making the commit wait. PostgreSQL's documentation says each commit \\\"will wait until confirmation is received that the commit has been written to the write-ahead log on disk of both the primary and standby server.\\\" Every write pays that wait, and if the standby is unreachable, commits wait on it.\"},\"name\":\"Can replication lag be zero, and does synchronous replication remove it?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"The acceptable lag is whatever the stale-read limit on your board allows, and no universal value exists. If the limit is shorter than 12 s, a replica applying 1,000 writes/s against 1,200 writes/s arriving fails that limit after 60 s. Alert when lag crosses that limit or keeps rising.\"},\"name\":\"How much replication lag is acceptable?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Lag keeps growing because writes arrive faster than the replica applies them. At 1,200 writes/s in and 1,000 writes/s applied, 200 writes join the queue each second, so 60 s leaves 12,000 behind. A bigger replica or fewer writes per replica turns that difference negative.\"},\"name\":\"Why does replication lag keep growing instead of settling?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q850\",\"@type\":\"Thing\",\"description\":\"Open-source relational database management system\",\"name\":\"MySQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/MySQL\",\"https://www.wikidata.org/wiki/Q850\",\"https://www.google.com/search?kgmid=/m/04y3k\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q627688\",\"@type\":\"Thing\",\"description\":\"technique for providing atomicity and durability in database systems, for crash and transaction recovery, by recording changes in a log written to stable storage before writing changes to the database\",\"name\":\"Write-ahead logging\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Write-ahead_logging\",\"https://www.wikidata.org/wiki/Q627688\",\"https://www.google.com/search?kgmid=/m/01kg_v\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q3884\",\"@type\":\"Organization\",\"description\":\"American multinational technology company\",\"name\":\"Amazon\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_(company)\",\"https://www.wikidata.org/wiki/Q3884\",\"https://www.google.com/search?kgmid=/m/0mgkg\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q621753\",\"@type\":\"Thing\",\"description\":\"cloud-based service\",\"name\":\"Amazon Relational Database Service\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_Relational_Database_Service\",\"https://www.wikidata.org/wiki/Q621753\",\"https://www.google.com/search?kgmid=/m/0ds41m8\"]}],\"name\":\"System design replication lag example: Stale reads\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/ffZmYO1bmNwH2roZ50ILeS-nUvwYWC4e.webp\"},\"url\":\"https://cogore.com/blog/system-design-replication-lag-example\"},{\"@id\":\"https://cogore.com/blog/system-design-replication-lag-example#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: System Administration Functions\",\"url\":\"https://www.postgresql.org/docs/current/functions-admin.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: The Cumulative Statistics System (pg_stat_replication)\",\"url\":\"https://www.postgresql.org/docs/current/monitoring-stats.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon RDS User Guide: Amazon CloudWatch metrics for Amazon RDS\",\"url\":\"https://docs.aws.amazon.com/AmazonRDS/latest/UserGuide/rds-metrics.html\"},{\"@type\":\"CreativeWork\",\"name\":\"MySQL 8.0 Reference Manual: SHOW REPLICA STATUS Statement\",\"url\":\"https://dev.mysql.com/doc/refman/8.0/en/show-replica-status.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL documentation: Write Ahead Log configuration\",\"url\":\"https://www.postgresql.org/docs/current/runtime-config-wal.html\"},{\"@type\":\"CreativeWork\",\"name\":\"MySQL documentation: Semisynchronous Replication\",\"url\":\"https://dev.mysql.com/doc/refman/8.4/en/replication-semisync.html\"},{\"@type\":\"CreativeWork\",\"name\":\"October 21 post-incident analysis (GitHub Blog)\",\"url\":\"https://github.blog/news-insights/company-news/oct21-post-incident-analysis/\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Log-Shipping Standby Servers\",\"url\":\"https://www.postgresql.org/docs/current/warm-standby.html\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-13\",\"description\":\"What does a system design replication lag example look like? A replica applying 1,000 writes/s against 1,200 falls 12 s behind. Learn the math and fixes.\",\"headline\":\"System design replication lag example: Stale reads\",\"image\":\"https://api.birchseek.com/m/ffZmYO1bmNwH2roZ50ILeS-nUvwYWC4e.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/system-design-replication-lag-example#webpage\"},\"keywords\":[\"system design replication lag example\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/system-design-replication-lag-example#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q850\"},{\"@id\":\"https://www.wikidata.org/wiki/Q627688\"},{\"@id\":\"https://www.wikidata.org/wiki/Q3884\"},{\"@id\":\"https://www.wikidata.org/wiki/Q621753\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":3005},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - replication lag
  - system design
  - read replicas
  - read-your-writes
  - failover
  - database replication
title: "System design replication lag example: Stale reads"
updatedDate: "2026-12-27"
---

**A system design replication lag example: a primary takes 1,200 writes/s, a replica applies 1,000/s, so after 60 s the replica is 12,000 writes (12 s) behind. A user saves a profile, reloads, and sees the old one. Lag is a queue growing by write rate minus apply rate each second; choose the fix by the stale read the product can tolerate.**

Read-heavy services add replicas to take reads off the primary. Reads spread out and primary CPU drops, but every replica now trails the primary. In this system design replication lag example, the service is a board with three targets: p99 latency, a cost limit and a stale-read limit.

The worked numbers show how to compute the backlog, pick a read-your-writes fix that fits the cost and staleness limits, measure lag with current tooling, and size failover loss.

> **Key Takeaways**
> - A replica that applies fewer writes/s than arrive never recovers on its own. It needs more capacity or fewer writes.
> - Read-your-writes routing trades primary load (reads/s) against staleness (seconds), and protects only the writer.
> - Failover loses lag (s) times write rate (writes/s).
> - Synchronous replication removes that loss but adds commit latency (ms) and can block writes.

## What is replication lag, and how does a replica fall behind?

Replication lag is the delay between a write committing on the primary and that write becoming visible on a replica. A replica falls behind whenever writes arrive faster than it applies them, and the backlog drains only when the apply rate is higher than the write rate.

![Illustration for What is replication lag, and how does a replica fall behind?](/blog/system-design-replication-lag-example/image-1-c621ede0a48d.webp)

The primary appends every change to a log. Each of your [read replicas](https://cogore.com/learn/read-replicas) reads that log and applies the changes at its own rate.

Assume a 60 s burst of 1,200 writes/s, a replica that applies 1,000 writes/s, and a normal write rate of 800 writes/s after the burst.

```text
Backlog growth   = 1,200 - 1,000 = 200 writes/s
Backlog at 60 s  = 200 x 60 = 12,000 writes
Lag              = backlog / apply rate = 12,000 / 1,000 = 12 s

Drain rate       = 1,000 - 800 = 200 writes/s
Time to drain    = 12,000 / 200 = 60 s
```

If writes stayed at 1,200/s, nothing would drain. After 10 minutes the backlog would be 200 x 600 = 120,000 writes, which is 120 s of lag, and it would keep growing.

Every usual cause moves either the apply rate or the write rate:

- Lower apply rate: a small replica, slow disks, or a long transaction that holds up replay while it runs.
- Higher write rate: a burst, a batch job, or more writers sending changes to one primary.

Network distance adds a fixed delay to each change instead, so a cross-region replica has a higher lag floor than a same-region one. That floor stays constant. Only the growing backlog makes lag unbounded.

## System design replication lag example: what does a save followed by a stale read look like?

A save followed by a stale read looks like this: a user commits a profile change on the primary, the next page load lands on a replica that is 12 s behind, and the old profile appears for 12 s.

Start with the board. Assume a profile service takes 12,000 req/s, 90% reads (10,800 reads/s) and 10% writes (1,200 writes/s). One primary takes every write, and 3 replicas share the reads at 3,600 reads/s each.

Assume the targets are read p99 under 100 ms, under 400 USD/mo, and a user must see their own save. Assume each replica can apply 1,000 writes/s while it also serves reads.

Next, compute the backlog. Each replica receives all 1,200 writes/s:

```text
backlog growth = 1,200 - 1,000 = 200 writes/s
after 60 s     = 200 x 60     = 12,000 writes behind
lag            = 12,000 / 1,000 = 12 s
```

A caught-up replica is never at 0 ms. Its floor is the link time plus apply time, so look up the same-region link on the latency ladder at cogore.com/numbers and add it.

Then walk the timeline. Assume the replicas have been saturated for 60 s when a user saves. The save sits behind 12,000 writes in the queue, and the queue drains at 1,000 writes/s.

| Time | Event | User sees |
|---|---|---|
| T+0 s | Save commits on the primary | "Saved" |
| T+0.8 s | Reload is routed to a replica | Old profile |
| T+6 s | Second reload, 6,000 writes still ahead of the save | Old profile |
| T+12 s | Replica applies the save | New profile |
| T+12 s | Backlog is now 12,000 + 2,400 - ... see below | Next save is stale for 14.4 s |

At T+12 s the queue holds 12,000 + (1,200 x 12) - (1,000 x 12) = 14,400 writes. The next save waits 14.4 s, and that wait keeps growing, so T+12 s is not recovery.

Finally, check the targets. Reads spread over 3 replicas, so read p99 can stay under 100 ms. Assume 3 replicas at 60 USD/mo each plus a primary at 120 USD/mo: 300 USD/mo, so the cost target passes.

The stale-read limit fails, because the user waited 12 s to see their own save. A bigger replica that applies more than 1,200 writes/s would drain the queue. Routing recent writers to the primary would fix their view without changing the lag.

Rebuild this on an empty board in the [Cogore sandbox](https://cogore.com/sandbox): place a primary, add 3 replicas, set the write rate above the apply rate, and watch the backlog climb.

## What happens when a replica cannot keep up with writes?

A replica that can't keep up with writes falls further behind every second, and waiting doesn't help: its backlog shrinks only when the apply rate rises above the write rate.

At 1,200 writes/s in and 1,000 writes/s applied, the backlog grows by 200 writes/s with no ceiling:

```text
after 60 s:   200 x 60  =  12,000 writes -> 12 s of apply work at 1,000/s
after 600 s:  200 x 600 = 120,000 writes -> 120 s of apply work at 1,000/s
```

Three fixes change one side of the subtraction or hide the result.

A bigger replica raises the apply rate. At 1,500 writes/s, the backlog drains at 300 writes/s, so 120,000 queued writes clear in 400 s. Every resized replica costs more USD/mo, and the queue grows again once writes climb past the new apply rate.

Fewer writes per replica lowers the arrival rate. Split the data into two partitions and each replica sees 600 writes/s, below its 1,000 writes/s capacity. The cost is more parts plus routing and operational work. It breaks when one hot key sends a single partition more than 1,000 writes/s.

Routing recent writers to the primary adds no parts. A user who just saved reads from the primary for a window, so the cost lands on the primary in req/s: every read from a user inside that window. It breaks when those reads saturate the primary, and the replica's backlog keeps growing, so other users still read stale data.

The first two fixes cut staleness for everyone. The third protects only the person who wrote. To reproduce the saturation, build the board in the Copies chapter of the core path and the Quorum world, both on the [system design level map](https://cogore.com/map). Take part prices from the Cogore numbers page so your USD/mo figures match the simulator.

## How do you fix stale reads caused by replication lag?

You fix stale reads after a write by sending that user's next reads to a copy that already has the write: the primary, a replica known to be caught up, or a replica you wait for.

| Option | Cost to the primary | Staleness | Failure behavior |
| --- | --- | --- | --- |
| Read any replica (baseline) | None | Up to the full lag | Old profile after a save |
| Pin to primary for a window | Reads of recent writers | None inside the window | Stale once lag exceeds the window |
| Route by commit position | Reads no replica can serve yet | None for the writer | Needs a session token; falls back to primary |
| Wait for catch-up | Reads that time out | None if the wait succeeds | Added read latency, then fallback |

Pinning sends a user's reads to the primary for a fixed window after a save. Its cost is the share of reads that return there. With assumed figures:

```text
Assumed: 3,000 reads/s, 10% from a user who saved in the last 15 s
Pin cost: 3,000 x 0.10 = 300 reads/s back on the primary
Lag at t = 60 s: 12,000 / 1,000 = 12 s  (15 s window holds)
Lag at t = 75 s: 15,000 / 1,000 = 15 s  (15 s window ends)
```

In the running example the backlog grows by 200 writes/s, so lag grows 0.2 s every second. A 15 s window stops covering the lag at t = 75 s, and stale reads return.

Routing by commit position records the primary's position after the commit and sends the user's reads only to a replica that has replayed at least that far. The [PostgreSQL manual](https://www.postgresql.org/docs/current/functions-admin.html) documents `pg_current_wal_lsn()` as returning "the current write-ahead log write location", and `pg_last_wal_replay_lsn()` as returning "the last write-ahead log location that has been replayed during recovery". The position is a log sequence number (LSN).

The primary pays only for reads that no replica can serve yet. Position routing breaks when the session token is lost or the replica doesn't report its position. A saturated replica never qualifies for recent writers, so all their reads return to the primary.

A replica read with a 200 ms catch-up wait holds the request until the replica reaches the user's write or the wait expires, and an expired wait sends the read to the primary. A replica 12 s behind never catches up within 200 ms, so each recent writer's read pays 200 ms and then lands on the primary anyway.

Against the board's targets, the stale-read limit applies to a user's own writes. Wait fails the p99 limit in the saturated case, because every recent-writer read pays the timeout. Pin passes while the window outlasts the lag, at 300 reads/s of primary load. Position routing passes at any lag, and its primary load matches pin's only when no replica has caught up.

None of the three fixes the cause: the replica still applies 1,000 writes/s against 1,200 arriving. A bigger replica or fewer writes per replica is still needed.

Where each option fits:

- Read any replica: data where an old value is harmless.
- Pin: a small recent-writer share and lag that stays below the window.
- Commit position: lag that varies, when you can carry a session token and replicas report their position.
- Wait: a replica that is usually a few milliseconds behind.

## How do you measure replication lag and what should you alert on?

You measure replication lag by reading the time-based lag your database reports for each replica, then alerting when it crosses the stale-read limit or keeps rising.

On a PostgreSQL primary, query `pg_stat_replication`, which returns one row per standby.

The manual defines `write_lag`, `flush_lag` and `replay_lag` as intervals, each measured from flushing recent WAL locally. The [PostgreSQL statistics docs](https://www.postgresql.org/docs/current/monitoring-stats.html) say that for `write_lag`, the standby has "written it (but not yet flushed it or applied it)". For `flush_lag`, it has "written and flushed it (but not yet applied it)". For `replay_lag`, it has "written, flushed and applied it".

A read sees a write only after the standby applies it, so compare `replay_lag` to your limit.

```sql
SELECT application_name,
       write_lag, flush_lag, replay_lag,
       pg_wal_lsn_diff(sent_lsn, replay_lsn) AS replay_gap_bytes
FROM pg_stat_replication;
```

The LSN columns are byte positions: `sent_lsn` is the last WAL location sent on the connection, and `replay_lsn` is the last location replayed on the standby. [`pg_wal_lsn_diff`](https://www.postgresql.org/docs/current/functions-admin.html) turns two positions into bytes. Keep bytes and intervals in separate panels.

On a MySQL replica, run `SHOW REPLICA STATUS`. Read `Seconds_Behind_Source`, which [MySQL's SHOW REPLICA STATUS docs](https://dev.mysql.com/doc/refman/8.0/en/show-replica-status.html) describe as the replica being behind processing the source binary log. Older docs and scripts use `SHOW SLAVE STATUS` and `Seconds_Behind_Master` for the same field, so update the scripts.

On managed services, graph the CloudWatch metric. [Amazon RDS](https://docs.aws.amazon.com/AmazonRDS/latest/UserGuide/rds-metrics.html) documents `ReplicaLag` as "the amount of time a read replica DB instance lags behind the source DB instance", in seconds. Check the unit of each metric before comparing it to a limit, or a 2,000 ms lag reads as 2,000 s.

Then write two alert rules. Assume the board's stale-read limit is 2 s and you sample every 15 s. In the running example the backlog grows by 200 writes/s against a 1,000/s apply rate, so lag rises 3 s per sample.

```text
PAGE  replay_lag > 2 s for 2 consecutive samples
WARN  replay_lag higher than the previous sample
      for 4 consecutive samples and above 0.5 s
```

The warn rule catches a growing queue before it crosses the page threshold.

## How much data does failover lose, and what does synchronous replication cost?

Failover loses every committed write the promoted replica doesn't have yet, and synchronous replication shrinks that loss by making each commit wait for a standby.

| | Async | Semi-sync | Sync |
| --- | --- | --- | --- |
| Commit waits for | Local write only | One standby to acknowledge receipt | Standby to confirm the write |
| Data lost on failover | The unreplicated backlog | Near zero while a standby answers | Zero for acknowledged commits |
| Standby unavailable | Writes continue | Falls back to async after a timeout | Commits block |

In the running example, 60 s in the backlog is (1,200 - 1,000) x 60 = 12,000 writes. If the primary dies now and those writes exist only there, promoting the replica loses all 12,000.

The rule of thumb is lag times rate: 12 s of lag at the replica's 1,000 writes/s is 12,000 writes. A healthy replica at 200 ms lag and 1,200 writes/s would lose about 240.

Synchronous replication closes that gap at a price. PostgreSQL's `synchronous_commit` setting "Specifies how much WAL processing must complete before the database server returns" success to the client, per the [PostgreSQL configuration docs](https://www.postgresql.org/docs/current/runtime-config-wal.html). Each commit now adds at least one round trip to the standby.

Read same-region and cross-region round trips at cogore.com/numbers. A cross-region standby makes every commit pay the larger one.

Availability is the second cost. When no standby can answer, commits wait, so writes stall until a standby returns or you change the setting.

MySQL's [semisynchronous replication docs](https://dev.mysql.com/doc/refman/8.4/en/replication-semisync.html) describe the other choice: when no replica acknowledges in time, "the source reverts to asynchronous replication." Writes keep flowing, and the zero-loss promise is gone until a replica catches up.

GitHub's [October 2018 postmortem](https://github.blog/news-insights/company-news/oct21-post-incident-analysis/) shows how small a trigger can be. It reports a connectivity loss of 43 seconds that led to 24 hours and 11 minutes of service degradation. For scale, 43 s at the example's 1,200 writes/s is 51,600 writes passing through one primary.

Where each mode fits:

- Async: read-heavy services where losing a few seconds of writes is acceptable and commit p99 matters most.
- Semi-sync: services that want near-zero loss in normal operation and can accept falling back to async during a standby outage.
- Sync: ledgers and orders where no acknowledged write may be lost and a stalled write path is the lesser failure.

## Frequently asked questions

### What is an example of replication lag in a system design interview?

A user saves a profile change on the primary, the next page load is served by a replica that has not yet applied that commit, and the old profile appears. The write wasn't lost. The replica was behind, and the gap closes only if the replica applies changes faster than new writes arrive.

### Can replication lag be zero, and does synchronous replication remove it?

Synchronous replication shrinks the gap by making the commit wait. [PostgreSQL's documentation](https://www.postgresql.org/docs/current/warm-standby.html) says each commit "will wait until confirmation is received that the commit has been written to the write-ahead log on disk of both the primary and standby server." Every write pays that wait, and if the standby is unreachable, commits wait on it.

### How much replication lag is acceptable?

The stale-read limit on your board sets the number, and no universal value exists. If the limit is shorter than the 12 s backlog in the running example, the 1,000 writes/s replica fails the board.

### Why does replication lag keep growing instead of settling?

The backlog grows whenever writes arrive faster than the replica applies them. At 1,200 writes/s in and 1,000 writes/s applied, 200 writes join the queue each second, so 60 s leaves 12,000 behind. A bigger replica or fewer writes per replica turns that difference negative.

## Next steps for your own system design replication lag example

Start by applying this system design replication lag example to your own system with three numbers: backlog growth (write rate minus apply rate, in writes/s), your stale-read limit in seconds, and failover loss (lag in seconds times write rate).

Today, write down the stale-read limit your product can tolerate, plus the write rate and replica apply rate you see in production.

This week, add the time-based lag metric for each replica and set the page and warn rules against that limit.

This month, pick one read-your-writes fix from the routing options, then size failover loss for your current write rate.

[Play the first level](https://cogore.com/play/signal-01) to practice finding the part that saturates first. When you want replicas on a board, the [level map](https://cogore.com/map) lists the Copies chapter and the Quorum world.

## Sources

[PostgreSQL Documentation: System Administration Functions](https://www.postgresql.org/docs/current/functions-admin.html) · [PostgreSQL Documentation: The Cumulative Statistics System…](https://www.postgresql.org/docs/current/monitoring-stats.html) · [MySQL 8.0 Reference Manual: SHOW REPLICA STATUS Statement](https://dev.mysql.com/doc/refman/8.0/en/show-replica-status.html) · [Amazon RDS User Guide: Amazon CloudWatch metrics for Amazon…](https://docs.aws.amazon.com/AmazonRDS/latest/UserGuide/rds-metrics.html) · [PostgreSQL documentation: Write Ahead Log configuration](https://www.postgresql.org/docs/current/runtime-config-wal.html) · [MySQL documentation: Semisynchronous Replication](https://dev.mysql.com/doc/refman/8.4/en/replication-semisync.html) · [October 21 post-incident analysis (GitHub Blog)](https://github.blog/news-insights/company-news/oct21-post-incident-analysis/) · [PostgreSQL Documentation: Log-Shipping Standby Servers](https://www.postgresql.org/docs/current/warm-standby.html)

Facts checked on 10 November 2026 against 8 sources.
