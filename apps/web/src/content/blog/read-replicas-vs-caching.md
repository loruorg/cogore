---
description: "Read replicas vs caching: use a cache for repeated reads, replicas for distinct reads that outgrow the primary. Compare the break-even math for both designs."
faq:
  - answer: "Use a cache when the same reads repeat, and read replicas when reads are distinct and the primary can't answer them all. Write-heavy loads gain little from either, since replicas take no writes and a cache absorbs only repeated reads. Try batching or partitioning."
    question: Cache or read replicas for a write-heavy load?
  - answer: Aurora can still need a cache when the same reads repeat. A read replica executes every read as a query against another copy of the data, while a cache hit returns a stored answer. Check the repeated-key share before adding one.
    question: Does Aurora still need a cache?
  - answer: A materialized view can replace both only for an expensive query. A materialized view precomputes the result once per refresh, so reads between refreshes see data as of the last one. For plain reads, a view, a cache and replicas solve different problems.
    question: Can a materialized view replace both?
  - answer: Start by measuring primary CPU, the req/s split between reads and writes, the repeated-key share or cache hit ratio, and the replica lag. Saturated CPU combined with distinct reads points to replicas, and a high repeated-key share points to a cache.
    question: What should I measure first?
image: /blog/read-replicas-vs-caching/featured-dc8a0bf9dc56.webp
image_alt: Illustration for Should you pick read replicas or caching?
publishDate: "2026-12-09"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/read-replicas-vs-caching#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\",\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]}],\"dateModified\":\"2027-01-02\",\"datePublished\":\"2026-12-09\",\"description\":\"Read replicas vs caching: use a cache for repeated reads, replicas for distinct reads that outgrow the primary. Compare the break-even math for both designs.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Use a cache when the same reads repeat, and read replicas when reads are distinct and the primary can't answer them all. Write-heavy loads gain little from either, since replicas take no writes and a cache absorbs only repeated reads. Try batching or partitioning.\"},\"name\":\"Cache or read replicas for a write-heavy load?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Aurora can still need a cache when the same reads repeat. A read replica executes every read as a query against another copy of the data, while a cache hit returns a stored answer. Check the repeated-key share before adding one.\"},\"name\":\"Does Aurora still need a cache?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A materialized view replaces neither, except for an expensive query: it precomputes the result once per refresh, so reads between refreshes see data as of the last one. For plain reads, a view, a cache and replicas solve different problems.\"},\"name\":\"Can a materialized view replace both?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Measure primary CPU, the req/s split between reads and writes, the repeated-key share or cache hit ratio, and replica lag. Saturated CPU with distinct reads points to replicas, and a high repeated-key share points to a cache.\"},\"name\":\"What should I measure first?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q47607\",\"@type\":\"Thing\",\"description\":\"relational database language that allows to extract from data tables a series of records with selection, sorting and computation criteria, or to update, delete or add records\",\"name\":\"SQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/SQL\",\"https://www.wikidata.org/wiki/Q47607\",\"https://www.google.com/search?kgmid=/m/075st\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q18754151\",\"@type\":\"Thing\",\"description\":\"relational database service from Amazon Web Services\",\"name\":\"Amazon Aurora\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_Aurora\",\"https://www.wikidata.org/wiki/Q18754151\",\"https://www.google.com/search?kgmid=/m/0129g592\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2445044\",\"@type\":\"Thing\",\"description\":\"database object that contains the results of a query\",\"name\":\"Materialized view\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Materialized_view\",\"https://www.wikidata.org/wiki/Q2445044\",\"https://www.google.com/search?kgmid=/m/0bdj2m\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q756100\",\"@type\":\"Thing\",\"description\":\"JavaScript runtime environment\",\"name\":\"Node.js\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Node.js\",\"https://www.wikidata.org/wiki/Q756100\",\"https://www.google.com/search?kgmid=/m/0bbxf89\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q848010\",\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\",\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]}],\"name\":\"Should you pick read replicas or caching?\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/qRGpU7o_0rDgbXCfpji3XUhz1MyPVj_T.webp\"},\"url\":\"https://cogore.com/blog/read-replicas-vs-caching\"},{\"@id\":\"https://cogore.com/blog/read-replicas-vs-caching#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"MySQL Reference Manual: Semisynchronous Replication\",\"url\":\"https://dev.mysql.com/doc/refman/8.0/en/replication-semisync.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL documentation: Log-Shipping Standby Servers\",\"url\":\"https://www.postgresql.org/docs/current/warm-standby.html\"},{\"@type\":\"CreativeWork\",\"name\":\"MySQL Reference Manual: Replication\",\"url\":\"https://dev.mysql.com/doc/refman/8.0/en/replication.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL documentation: System Administration Functions\",\"url\":\"https://www.postgresql.org/docs/current/functions-admin.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon Aurora User Guide: Amazon CloudWatch metrics for Amazon Aurora\",\"url\":\"https://docs.aws.amazon.com/AmazonRDS/latest/AuroraUserGuide/Aurora.AuroraMonitoring.Metrics.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Azure Architecture Center: Cache-Aside pattern\",\"url\":\"https://learn.microsoft.com/en-us/azure/architecture/patterns/cache-aside\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon ElastiCache: Caching strategies\",\"url\":\"https://docs.aws.amazon.com/AmazonElastiCache/latest/dg/Strategies.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Scaling Memcache at Facebook (NSDI 2013)\",\"url\":\"https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf\"},{\"@type\":\"CreativeWork\",\"name\":\"Cogore: learn system design by playing\",\"url\":\"https://cogore.com/\"},{\"@type\":\"CreativeWork\",\"name\":\"About Cogore\",\"url\":\"https://cogore.com/about\"}],\"dateModified\":\"2027-01-02\",\"datePublished\":\"2026-12-09\",\"description\":\"Read replicas vs caching: use a cache for repeated reads, replicas for distinct reads that outgrow the primary. Compare the break-even math for both designs.\",\"headline\":\"Should you pick read replicas or caching?\",\"image\":\"https://api.birchseek.com/m/qRGpU7o_0rDgbXCfpji3XUhz1MyPVj_T.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/read-replicas-vs-caching#webpage\"},\"keywords\":[\"read replicas vs caching\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/read-replicas-vs-caching#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q47607\"},{\"@id\":\"https://www.wikidata.org/wiki/Q18754151\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2445044\"},{\"@id\":\"https://www.wikidata.org/wiki/Q756100\"},{\"@id\":\"https://www.wikidata.org/wiki/Q848010\"},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2300},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - read replicas
  - caching
  - database scaling
  - replication lag
  - cache invalidation
  - system design
title: Should you pick read replicas or caching?
updatedDate: "2027-01-02"
---

**In read replicas vs caching, the deciding question is which part saturates: a cache removes repeated reads from the database, while read replicas add database capacity for distinct reads. Fix one expensive query first, use both only if both limits bind, and use neither if the targets already pass. Reads that must see a write immediately go to the primary.**

02:47. Assume 2,000 req/s reach a database that can answer 1,000. Requests queue, the p99 climbs, and the pager is loud.

Someone has to settle read replicas vs caching before the next peak, and the dashboard alone won't say which. Either fix can get the primary under its limit, but a [cache](https://cogore.com/learn/caching) fails one way and [read replicas](https://cogore.com/learn/read-replicas) fail another.

> **Key Takeaways**
> - Replicas add no write capacity: every write still lands on the primary.
> - Break-even leaves the primary 100% busy, so size the hit ratio or replica count for a lower load.
> - Replication lag and cache staleness each need a stated plan for reads that must see a user's own write.
> - If a replica fails or lags, its reads shift to the primary, which can overload it.

## Read replicas vs caching: which one does your load need?

Your load needs a cache when the same reads repeat, read replicas when distinct reads outgrow the primary, and a query fix when one expensive statement dominates.

![Illustration for Read replicas vs caching: which one does your load need?](/blog/read-replicas-vs-caching/image-1-883cb265e26d.webp)

| Diagnosis | What you see | Fix | Trade-off |
| --- | --- | --- | --- |
| One expensive query | One query dominates primary CPU, slow at any traffic | Rewrite the query or add an index | Index adds write cost and disk |
| Too many distinct reads | Primary saturated, few keys repeat | Add read replicas | Lag, and writes still hit the primary |
| Same reads repeating | A few keys make most requests | Add a cache | Stale entries, invalidation |
| Both | Misses alone still exceed the primary | Cache first, replicas for misses | Two systems to run |
| Neither | Primary is under its limit | Change nothing | None |

An expensive query is fixed by neither a cache nor replicas. Rewrite it or index it before adding parts.

A [cache](https://cogore.com/learn/caching) keeps copies of recent answers close to the caller. A [read replica](https://cogore.com/learn/read-replicas) is a second copy of the database that answers reads.

A read replica runs each query against another copy of the data. A cache reuses a result that it already has.

Both options trade away freshness:

- Replicas: a replica may not have applied the latest write yet, so reads that must see a write immediately go to the primary.

- Caches: a cache serves whatever it stored last. You pick a TTL or invalidate on write, and a missed invalidation serves old data until the entry expires.

Two more outcomes are possible:

- Use both when the cache absorbs the repeats and the remaining misses still exceed what the primary can answer.
- Use neither when the primary already passes your targets, because the cheaper design that still passes is the better one.

## Read replicas vs caching: how many req/s reach the primary?

With 2,000 req/s offered, a single database receives all 2,000, a cache at an assumed 80% hit ratio sends 560 to the primary, and two replicas send it 800.

The primary answers 1,000 req/s. The read/write mix is an assumption: 90% reads, 10% writes. The hit ratio and the replica count are assumptions too, not measurements.

```text
Offered: 2,000 req/s = 1,800 reads/s + 200 writes/s
Primary capacity: 1,000 req/s

A. Single database
   2,000 req/s -> primary (2.0x capacity, 1,000 req/s unanswered)
   Threatens: p99 and error rate

B. Cache, assumed hit ratio 80%
   misses = 1,800 x (1 - 0.80) = 360 req/s
   primary = 200 writes + 360 misses = 560 req/s (56%)
   Break-even: 200 + 1,800 x (1 - h) <= 1,000
               h >= 0.556, so at least 55.6%

C. N replicas, reads spread evenly over N+1 nodes
   N = 1: 200 + 1,800 / 2 = 1,100 req/s -> fails
   N = 2: 200 + 1,800 / 3 =   800 req/s -> passes
   Break-even: N + 1 >= 2.25, so N = 2
```

Break-even leaves the primary at 100% busy, and a part at 100% queues. Aim lower. For a primary held at 700 req/s, the cache needs a hit ratio of at least 72.2%.

The two fixes saturate different parts. The cache removes repeated reads before they reach the database.

Read replicas run queries against another copy of the data, so every distinct read still runs a full query somewhere. Writes never leave the primary in either design.

Cost comes next:

- Two replicas add two database nodes.
- The cache adds one cache node.

Read both unit prices at [cogore.com/numbers](https://cogore.com/numbers) and multiply by node count to get USD/mo. If one cache node costs less than two database nodes, the cache is cheaper, and the cheaper design that passes the p99 target is the better one.

Cloud provider prices differ from Cogore's. Check a provider's own pricing page and its date before comparing.

Each design also has a condition. The cache needs a hit ratio that holds: after a cold start it falls toward 0%, and 2,000 req/s reach the primary again.

Replicas need capacity for every distinct read, however rarely each one repeats. The [single database vs read replicas comparison](https://cogore.com/vs/single-database-vs-read-replicas) sets the two designs side by side.

To test both on a running board, pick a level from the [level map](https://cogore.com/map) and watch which part glows hot.

## Can read replicas replace a cache?

Read replicas can't replace a cache, because a replica runs every read as a full query while a cache hit returns an answer that's already stored.

Follow one read down each path:

- Cache hit: the app asks memory for a key and gets the value back.

- Replica: the request crosses the network, the server parses the SQL, plans it, checks its buffer pool, may touch disk, and builds a result to send back.

The latency ladder at cogore.com/numbers prices the memory, network and disk steps on one scale. Its figures are simulator numbers, not measurements from a real cloud.

A replica does give you two things:

- More capacity for distinct reads, because the work spreads across more copies of the data.
- A standby that can take over if the primary fails.

A replica doesn't make a single read faster, and it doesn't relieve [repeated hot keys](https://cogore.com/blog/hot-key-problem-solution). If one key is read 500 times a second and you run two replicas, each replica still executes about 250 identical queries a second.

A cache runs that query once, then serves the rest from memory.

A cache wins clearly when the same reads repeat. A URL shortener serving redirects fits: if a small set of short codes draws most of the traffic, each answer is one stored value.

The concept pages on [caching](https://cogore.com/learn/caching) and [read replicas](https://cogore.com/learn/read-replicas) cover the numbers.

## What does a user see when a write meets a replica read?

A user who saves a change and reloads can see the old value, because the replica that answers the reload may not have applied the write yet.

The sequence has four steps:

1. You save a new display name.
2. The primary commits it.
3. Your next page load goes to a replica that is still behind.
4. The page shows the old name.

[PostgreSQL's high availability chapter](https://www.postgresql.org/docs/current/warm-standby.html) says streaming replication is asynchronous by default, so "there is a small delay between committing a transaction in the primary and the changes becoming visible in the standby."

[The MySQL manual](https://dev.mysql.com/doc/refman/8.0/en/replication.html) says "Replication is asynchronous by default." Its [semi-synchronous replication option](https://dev.mysql.com/doc/refman/8.0/en/replication-semisync.html) waits for a replica to acknowledge receipt, and the replica does that "only after the events have been written to its relay log and flushed to disk."

Receipt is not the same as applied, so a synchronous-looking replica can still serve stale reads.

Shared storage doesn't close the gap either. Amazon's [Aurora replication documentation](https://docs.aws.amazon.com/AmazonRDS/latest/AuroraUserGuide/Aurora.Replication.html) calls Aurora Replicas "fully dedicated to read operations on your cluster volume," yet [Aurora's CloudWatch metrics](https://docs.aws.amazon.com/AmazonRDS/latest/AuroraUserGuide/Aurora.AuroraMonitoring.Metrics.html) still include a replica lag measure, "the amount of lag when replicating updates from the primary instance."

A save followed by a reload on an Aurora Replica can return the old value too. There are three standard fixes:

- Read your own writes from the primary: the user who just wrote reads from the primary.
- Pin to the primary for a time window: after a write, that user's reads stay on the primary for a few seconds.
- Run a position check: compare the replica's replayed log position with the write's position. PostgreSQL's [`pg_last_wal_replay_lsn` function](https://www.postgresql.org/docs/current/functions-admin.html) "Returns the last write-ahead log location that has been replayed during recovery."

A cache has the same flaw. Cache-aside invalidates on write, but the [Azure Architecture Center's cache-aside page](https://learn.microsoft.com/en-us/azure/architecture/patterns/cache-aside) says the pattern doesn't "guarantee consistency between the data store and the cache," so a TTL only bounds the staleness.

Write-through helps because, in [Amazon ElastiCache's caching strategies](https://docs.aws.amazon.com/AmazonElastiCache/latest/dg/Strategies.html), it "adds data or updates data in the cache whenever data is written to the database." It costs an extra cache write on every save.

In both designs, a read that needs the latest value goes to the primary. Every such read shrinks the gain from either fix. The [read replicas](https://cogore.com/learn/read-replicas) and [caching](https://cogore.com/learn/caching) concept pages show the effect.

## Read replicas vs caching under load: how does each fail?

A cache fails by sending reads to the primary all at once, while read replicas fail by serving old data or by pushing their share of traffic back onto the primary.

| Failure | Cache | Replicas | What to do |
| --- | --- | --- | --- |
| Cold start | Empty cache sends every read to the primary | New replica must catch up first | Warm the cache; add replicas before the peak |
| Stampede | Many requests miss one key at once | Not affected | Leases or request coalescing; TTL jitter |
| Hot keys and eviction | Full memory evicts keys; one hot key can overload one node | Distinct reads spread out, but a hot row hits every node | Set a memory limit and policy; cache the hot row |
| Stale reads | Old value until TTL or invalidation | Lag after a write | Lag-aware routing; read own writes from the primary |
| Node failure | Lost node is a cold start | Traffic shifts to the primary | Spare headroom on the primary |

The NSDI 2013 paper ["Scaling Memcache at Facebook"](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf) describes the thundering herd on a missed key. Its authors wrote: "We introduce a mechanism we call leases to address two problems: stale sets and thundering herds."

Request coalescing and TTL jitter aim at the same herd: one request refills a key, and keys don't all expire together.

When a full cache evicts a hot key, every read of that key becomes a primary read.

The arithmetic sets the headroom. If 2,000 req/s is 1,800 reads and 200 writes, a primary with two replicas gets 200 + 600 = 800 req/s.

Lose one replica and the primary gets 200 + 900 = 1,100 req/s, past the 1,000 it can answer. A cold cache sends all 2,000.

On a board, the part that glows hot tells you which failure you built. The [caching](https://cogore.com/learn/caching) and [read replicas](https://cogore.com/learn/read-replicas) concept pages show each one.

Pick by fit:

- A cache fits repeated reads that can tolerate a short stale window, with leases in place.
- Replicas fit distinct reads that outgrow the primary, with the primary sized to survive one replica loss.

## Frequently asked questions

### Cache or read replicas for a write-heavy load?

Use a cache when the same reads repeat, and read replicas when reads are distinct and the primary can't answer them all. Write-heavy loads gain little from either, since replicas take no writes and a cache absorbs only repeated reads. Try batching or partitioning.

### Does Aurora still need a cache?

Aurora can still need a cache when the same reads repeat. A read replica executes every read as a query against another copy of the data, while a cache hit returns a stored answer. Check the repeated-key share before adding one.

### Can a materialized view replace both?

A materialized view replaces neither, except for an expensive query: it precomputes the result once per refresh, so reads between refreshes see data as of the last one. For plain reads, a view, a cache and replicas solve different problems.

### What should I measure first?

Measure primary CPU, the req/s split between reads and writes, the repeated-key share or cache hit ratio, and replica lag. Saturated CPU with distinct reads points to replicas, and a high repeated-key share points to a cache.

## Run both designs on a board and keep the cheaper one that passes

Before the next peak, settle read replicas vs caching with four numbers:

- The read split
- req/s
- The p99 target
- The USD/mo cap

Put them into the break-even formulas for hit ratio and replica count, then set a headroom target below 100% busy.

Build each design on a board and compare which part glows hot, the p99 and the monthly cost. [Cogore](https://cogore.com/) is free and runs in the browser, and play starts with no account.

[The same design always gets the same result](https://cogore.com/about) in the deterministic simulation, so any change in a number comes from your change.

[Play level 1](https://cogore.com/play/signal-01) and test your first fix on a live board.

## Sources

[PostgreSQL documentation: Log-Shipping Standby Servers](https://www.postgresql.org/docs/current/warm-standby.html) · [MySQL Reference Manual: Replication](https://dev.mysql.com/doc/refman/8.0/en/replication.html) · [MySQL Reference Manual: Semisynchronous Replication](https://dev.mysql.com/doc/refman/8.0/en/replication-semisync.html) · [Amazon Aurora User Guide: Amazon CloudWatch metrics for…](https://docs.aws.amazon.com/AmazonRDS/latest/AuroraUserGuide/Aurora.AuroraMonitoring.Metrics.html) · [PostgreSQL documentation: System Administration Functions](https://www.postgresql.org/docs/current/functions-admin.html) · [Azure Architecture Center: Cache-Aside pattern](https://learn.microsoft.com/en-us/azure/architecture/patterns/cache-aside) · [Amazon ElastiCache: Caching strategies](https://docs.aws.amazon.com/AmazonElastiCache/latest/dg/Strategies.html) · [Scaling Memcache at Facebook (NSDI 2013)](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf). Every other source is linked where the article cites it.

Facts checked on 6 December 2026 against 10 sources.
