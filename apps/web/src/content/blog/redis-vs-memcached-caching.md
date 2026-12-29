---
description: Redis vs Memcached for caching? Pick Memcached for small values you can lose, Redis for replicas or persistence. Learn how a restart hits your database.
faq:
  - answer: Memcached supports SASL authentication and TLS, so a cache on a shared network does not need to accept anonymous plain-text connections. Both features are opt-in, so you need to check that your Memcached build and your client library actually enable them before relying on them.
    question: Does Memcached support authentication and TLS?
  - answer: You can disable both RDB and AOF persistence in Redis if it is only a cache, and the Redis docs say this is sometimes used when caching. After a restart the node starts empty, so the hit rate is 0% until the cache refills.
    question: "Can I turn off persistence in Redis if it's only a cache?"
  - answer: Valkey does not change which cache you pick, because only the name and license differ from Redis. Valkey is a BSD fork of Redis announced by the Linux Foundation, so you can still decide on load, hit rate and database limit as before.
    question: Does Valkey change which cache I pick?
image: /blog/redis-vs-memcached-caching/featured-2286b9242101.webp
image_alt: "Illustration for Redis vs memcached for caching: Which to pick?"
publishDate: "2026-12-17"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/redis-vs-memcached-caching#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q306661\",\"@type\":\"Thing\",\"description\":\"software that caches strings in computer memory, often used for web sites\",\"name\":\"Memcached\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Memcached\",\"https://www.wikidata.org/wiki/Q306661\",\"https://www.google.com/search?kgmid=/m/028hdl\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\",\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-17\",\"description\":\"Redis vs Memcached for caching? Pick Memcached for small values you can lose, Redis for replicas or persistence. Learn how a restart hits your database.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Memcached supports SASL authentication and TLS, so a cache on a shared network does not need to accept anonymous plain-text connections. Both features are opt-in, so you need to check that your Memcached build and your client library actually enable them before relying on them.\"},\"name\":\"Does Memcached support authentication and TLS?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"You can disable both RDB and AOF persistence in Redis if it is only a cache, and the Redis docs say this is sometimes used when caching. After a restart the node starts empty, so the hit rate is 0% until the cache refills.\"},\"name\":\"Can I turn off persistence in Redis if it's only a cache?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Valkey does not change which cache you pick, because only the name and license differ from Redis. Valkey is a BSD fork of Redis announced by the Linux Foundation, so you can still decide on load, hit rate and database limit as before.\"},\"name\":\"Does Valkey change which cache I pick?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\",\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q125195483\",\"@type\":\"Thing\",\"description\":\"NoSQL database management software forked from Redis\",\"name\":\"Valkey\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Valkey\",\"https://www.wikidata.org/wiki/Q125195483\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q555032\",\"@type\":\"Thing\",\"description\":\"microprocessor with more than one processing unit\",\"name\":\"Multi-core processor\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Multi-core_processor\",\"https://www.wikidata.org/wiki/Q555032\",\"https://www.google.com/search?kgmid=/m/09h1l3\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q192588\",\"@type\":\"Thing\",\"description\":\"digital database whose organization is based on the relational model of data\",\"name\":\"Relational database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Relational_database\",\"https://www.wikidata.org/wiki/Q192588\",\"https://www.google.com/search?kgmid=/m/0119v3m2\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q332903\",\"@type\":\"Thing\",\"description\":\"new program, and line of software development, derived from an existing one\",\"name\":\"Fork\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Fork_(software_development)\",\"https://www.wikidata.org/wiki/Q332903\",\"https://www.google.com/search?kgmid=/m/01ryv7\"]}],\"name\":\"Redis vs memcached for caching: Which to pick?\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/C4_7cFODu3F6lLrzsO_l61GhdowmPZhg.webp\"},\"url\":\"https://cogore.com/blog/redis-vs-memcached-caching\"},{\"@id\":\"https://cogore.com/blog/redis-vs-memcached-caching#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q306661\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Redis benchmark | Redis Docs\",\"url\":\"https://redis.io/docs/latest/operate/oss_and_stack/management/optimization/benchmarks/\"},{\"@type\":\"CreativeWork\",\"name\":\"Redis strings\",\"url\":\"https://redis.io/docs/latest/develop/data-types/strings/\"},{\"@type\":\"CreativeWork\",\"name\":\"Redis Adopts Dual Source-Available Licensing\",\"url\":\"https://redis.io/blog/redis-adopts-dual-source-available-licensing/\"},{\"@type\":\"CreativeWork\",\"name\":\"Linux Foundation Launches Open Source Valkey Community\",\"url\":\"https://www.linuxfoundation.org/press/linux-foundation-launches-open-source-valkey-community\"},{\"@type\":\"CreativeWork\",\"name\":\"memcached - a distributed memory object caching system\",\"url\":\"https://memcached.org/\"},{\"@type\":\"CreativeWork\",\"name\":\"Redis persistence\",\"url\":\"https://redis.io/docs/latest/operate/oss_and_stack/management/persistence/\"},{\"@type\":\"CreativeWork\",\"name\":\"redis.conf for Redis 7.2\",\"url\":\"https://raw.githubusercontent.com/redis/redis/7.2/redis.conf\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-17\",\"description\":\"Redis vs Memcached for caching? Pick Memcached for small values you can lose, Redis for replicas or persistence. Learn how a restart hits your database.\",\"headline\":\"Redis vs memcached for caching: Which to pick?\",\"image\":\"https://api.birchseek.com/m/C4_7cFODu3F6lLrzsO_l61GhdowmPZhg.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/redis-vs-memcached-caching#webpage\"},\"keywords\":[\"redis vs memcached for caching\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/redis-vs-memcached-caching#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\"},{\"@id\":\"https://www.wikidata.org/wiki/Q125195483\"},{\"@id\":\"https://www.wikidata.org/wiki/Q555032\"},{\"@id\":\"https://www.wikidata.org/wiki/Q192588\"},{\"@id\":\"https://www.wikidata.org/wiki/Q332903\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1231},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - redis
  - memcached
  - caching
  - cache persistence
  - hit rate
  - valkey
title: "Redis vs memcached for caching: Which to pick?"
updatedDate: "2026-12-27"
---

**In redis vs memcached for caching, the right pick is the cheaper design that keeps the database under its limit. Memcached fits plain get/set of small values on one multi-core node, where losing the cache is survivable. Redis fits when you need replicas, optional persistence, larger values or data structures.**

02:47. 2,000 req/s reach a database that answers 1,000. Half the requests wait, errors start, and p99 climbs with every second of backlog. A cache closes that gap, so measure the gap before you choose the cache.

> **Key Takeaways**
> - A restart means 0% hits: 2,000 req/s hit a 1,000 req/s database until the cache refills.
> - Plain get/set uses none of Redis's data types, yet you still operate them.
> - Redis mostly executes commands on one thread, which caps command work per node ([Redis benchmark docs](https://redis.io/docs/latest/operate/oss_and_stack/management/optimization/benchmarks/)).
> - At 2,000 req/s and a 1,000 req/s database, losing 1 of 4 cache nodes passes; losing 1 of 2 fails.

## Redis vs Memcached for caching: which one fits your load?

Memcached fits a cache-aside layer of small values you can afford to lose, and Redis fits a cache that must survive restarts, replicate or hold more than strings.

![Illustration for Redis vs Memcached for caching: which one fits your load?](/blog/redis-vs-memcached-caching/image-1-0463984a0576.webp)

| Criterion | Memcached | Redis |
| --- | --- | --- |
| Data model | Key-value, strings and objects | Strings, hashes, lists, sets, sorted sets, streams |
| Persistence | In-memory | Optional RDB snapshots and AOF |
| Value size | Small chunks | Strings up to 512 MB |

[Memcached's own site](https://memcached.org/) describes "an in-memory key-value store for small chunks of arbitrary data (strings, objects) from results of database calls, API calls, or page rendering." That matches a cache-aside layer with little to configure.

Redis can reload a snapshot on restart, so the cache starts mostly warm and 2,000 req/s don't all land on a 1,000 req/s database. A Redis replica works like a read replica: a second copy you can promote when the primary dies.

Redis's extra features also cost operating time. Its types are strings, hashes, lists, sets, sorted sets, bitmaps, hyperloglogs, geospatial indexes and streams. A get/set workload still needs its memory and persistence options set.

Which Redis to run is now a licensing question as well. [Redis Ltd announced](https://redis.io/blog/redis-adopts-dual-source-available-licensing/) that Redis adopts dual source-available licensing, and the [Linux Foundation launched](https://www.linuxfoundation.org/press/linux-foundation-launches-open-source-valkey-community) an open source Valkey community.

## Redis vs memcached for caching: what happens to the database on a restart?

A cache restart drops the hit rate to 0%, so the full request load lands on the database until the cache refills.

If you serve 2,000 req/s and your database answers 1,000 req/s, the load that reaches the database is the load times the miss rate:

```text
load x (1 - hit rate) = req/s reaching the database

90% hit: 2,000 x 0.10 =   200 req/s  (under the 1,000 limit)
50% hit: 2,000 x 0.50 = 1,000 req/s  (at the limit)
 0% hit: 2,000 x 1.00 = 2,000 req/s  (double the limit)
```

At 0%, the database falls behind:

- It receives 1,000 req/s more than it can answer.
- The backlog grows by 1,000 requests each second.
- Every new request waits behind it, so p99 passes your target and won't ease until the backlog clears.

 Cogore's [caching concept page](https://cogore.com/learn/caching) shows the same effect on a board.

Memcached keeps data in RAM, so a plain restart means a cold cache.

Redis offers two persistence modes. The [Redis persistence docs](https://redis.io/docs/latest/operate/oss_and_stack/management/persistence/) say RDB "performs point-in-time snapshots of your dataset at specified intervals," and AOF "logs every write operation received by the server" and replays it at startup.

On restart, each mode leaves a different gap:

- RDB restores the last snapshot. Keys written after it are misses that go to the database.
- AOF restores nearly everything, so far fewer misses reach the database.

Snapshots have a cost. The docs warn that RDB forks a child process, which "may result in Redis stopping serving clients for some milliseconds or even for one second" on a large dataset.

The [default redis.conf in 7.2](https://raw.githubusercontent.com/redis/redis/7.2/redis.conf) sets `save 3600 1 300 100 60 10000` and `appendonly no`, so snapshots are on and AOF is off.

[Play level 1](https://cogore.com/play/signal-01) and cut the hit rate on the board to watch the queue form.

## How do cores, memory and node failures differ?

Cores, memory and node loss decide how many nodes you run and how much traffic each failure sends to the database.

On cores, the [Redis benchmark docs](https://redis.io/docs/latest/operate/oss_and_stack/management/optimization/benchmarks/) say "Redis is, mostly, a single-threaded server from the POV of commands execution (actually modern versions of Redis use threads for different things). It is not designed to benefit from multiple CPU cores."

The same page says people "are supposed to launch several Redis instances to scale out on several cores if needed." On an 8-vCPU machine, one Redis instance executes commands on one core, so you run several instances to use the rest. Each extra instance is another process to:

- size
- monitor
- shard across

Value size rarely limits a cache. The [Redis strings docs](https://redis.io/docs/latest/develop/data-types/strings/) say "By default, a single Redis string can be a maximum of 512 MB." A cache of small JSON values never gets near that limit.

With client-side sharding, the client hashes each key to pick a node, so the nodes never talk to each other.

Cogore's [partitioning concept page](https://cogore.com/learn/partitioning) shows why a key always lands on the same node.

When a node dies, its share of keys is gone, and those reads miss and go to the database. Assume 2,000 req/s, a 90% hit rate and a database that answers 1,000 req/s:

```text
4 nodes, lose 1: hit rate 90% x 0.75 = 67.5%
  misses = 2,000 x 32.5% = 650 req/s (database limit 1,000: passes)
2 nodes, lose 1: hit rate 90% x 0.50 = 45%
  misses = 2,000 x 55% = 1,100 req/s (database limit 1,000: fails)
```

Two caveats on that arithmetic:

- It assumes keys and traffic spread evenly. If they don't, losing the busiest node costs more.
- More, smaller nodes shrink what one failure costs.

## Frequently asked questions

### Does Memcached support authentication and TLS?

Check what your build and client library support before you put a cache on a shared network.

### Can I turn off persistence in Redis if it's only a cache?

You can disable both RDB and AOF, and the [Redis persistence docs](https://redis.io/docs/latest/operate/oss_and_stack/management/persistence/) say this is sometimes used when caching. After a restart the node starts empty, so the hit rate is 0% until it refills.

### Does Valkey change which cache I pick?

Valkey is a BSD fork of Redis announced by the Linux Foundation, so decide on load, hit rate and database limit as before.

## Run the cache restart on a board

Before you pick between Redis and Memcached for caching, write down the test:

- the load in req/s
- the database ceiling in req/s
- the p99 target
- the cheapest design that passes

Then [play the first level](https://cogore.com/play/signal-01), put a cache in front of a database that can't answer the load, pull the cache out, and watch the misses pile onto the database. The [level map](https://cogore.com/map) lists the caching chapter. To size the servers behind the cache, see [how many servers 2,000 req/s needs](https://cogore.com/blog/how-many-servers-2000-rps).

## Sources

[Redis benchmark | Redis Docs](https://redis.io/docs/latest/operate/oss_and_stack/management/optimization/benchmarks/) · [memcached - a distributed memory object caching system](https://memcached.org/) · [Redis Adopts Dual Source-Available Licensing](https://redis.io/blog/redis-adopts-dual-source-available-licensing/) · [Linux Foundation Launches Open Source Valkey Community](https://www.linuxfoundation.org/press/linux-foundation-launches-open-source-valkey-community) · [Redis persistence](https://redis.io/docs/latest/operate/oss_and_stack/management/persistence/) · [redis.conf for Redis 7.2](https://raw.githubusercontent.com/redis/redis/7.2/redis.conf) · [Redis strings](https://redis.io/docs/latest/develop/data-types/strings/)

Facts checked on 16 December 2026 against 7 sources.
