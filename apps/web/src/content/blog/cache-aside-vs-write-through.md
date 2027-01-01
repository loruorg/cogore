---
description: "Cache aside vs write through: which to pick? Choose cache-aside with a short TTL unless users must read their own write. Compare costs and failure cases."
faq:
  - answer: "Use cache-aside with a short TTL when reads dominate and a brief stale read after a write is acceptable. Choose write-through when a user must read their own write right away and the extra write latency and memory fit your budget. Cache-aside alone doesn't guarantee consistency, per the Azure Architecture Center."
    question: Should I use cache-aside or write-through?
  - answer: "Write-through and read-through are separate choices: read-through decides how a missing key gets into the cache, and write-through decides how a write reaches the database. Because the two are independent, you can pair write-through with cache-aside reads. Our cache-aside vs write-through comparison runs both on one workload."
    question: Is write-through the same as read-through?
  - answer: "You can do write-through with plain Redis, but it is application code: update the database, then SET the key in the same code path. Nothing in that setup calls your database for you, so a failure between the two steps needs a retry or a DEL from your code."
    question: Can I do write-through with plain Redis?
  - answer: "Delete the key, because a SET can leave a wrong value for a full TTL when two writers race. Deleting narrows the stale window but doesn't close it: a slow reader can refill the old row after your DEL. The next read of that key misses the cache and queries the database once."
    question: Should I delete or update the cache key on write?
image: /blog/cache-aside-vs-write-through/featured-eaf839faf99b.webp
image_alt: "Illustration for Cache aside vs write through: Pick by your ratio"
publishDate: "2026-11-19"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/cache-aside-vs-write-through#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q105872075\",\"@type\":\"Thing\",\"description\":\"programming pattern that reads/writes data to/from both fast cache and slower storage that may improve performance and safety\",\"name\":\"cache-aside pattern\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q105872075\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\",\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]}],\"dateModified\":\"2027-01-01\",\"datePublished\":\"2026-11-19\",\"description\":\"Cache aside vs write through: which to pick? Choose cache-aside with a short TTL unless users must read their own write. Compare costs and failure cases.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Use cache-aside with a short TTL when reads dominate and a brief stale read after a write is acceptable. Choose write-through when a user must read their own write right away and the extra write latency and memory fit your budget. Cache-aside alone doesn't guarantee consistency, per the Azure Architecture Center.\"},\"name\":\"Should I use cache-aside or write-through?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Write-through and read-through are separate choices: read-through decides how a missing key gets into the cache, and write-through decides how a write reaches the database. Because the two are independent, you can pair write-through with cache-aside reads. Our cache-aside vs write-through comparison runs both on one workload.\"},\"name\":\"Is write-through the same as read-through?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"You can do write-through with plain Redis, but it is application code: update the database, then SET the key in the same code path. Nothing in that setup calls your database for you, so a failure between the two steps needs a retry or a DEL from your code.\"},\"name\":\"Can I do write-through with plain Redis?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Delete the key, because a SET can leave a wrong value for a full TTL when two writers race. Deleting narrows the stale window but doesn't close it: a slow reader can refill the old row after your DEL. The next read of that key misses the cache and queries the database once.\"},\"name\":\"Should I delete or update the cache key on write?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q166142\",\"@type\":\"Thing\",\"description\":\"software program or group of programs designed for end-users\",\"name\":\"Application software\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Application_software\",\"https://www.wikidata.org/wiki/Q166142\",\"https://www.google.com/search?kgmid=/m/02bj4k\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\",\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q756100\",\"@type\":\"Thing\",\"description\":\"JavaScript runtime environment\",\"name\":\"Node.js\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Node.js\",\"https://www.wikidata.org/wiki/Q756100\",\"https://www.google.com/search?kgmid=/m/0bbxf89\"]}],\"name\":\"Cache aside vs write through: Pick by your ratio\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/ophaHpm3wxTQk_XYlLo6R0xy7WP_fiQr.webp\"},\"url\":\"https://cogore.com/blog/cache-aside-vs-write-through\"},{\"@id\":\"https://cogore.com/blog/cache-aside-vs-write-through#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q105872075\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"DEL | Redis Docs\",\"url\":\"https://redis.io/docs/latest/commands/del/\"},{\"@type\":\"CreativeWork\",\"name\":\"Cache-Aside pattern - Azure Architecture Center | Microsoft Learn\",\"url\":\"https://learn.microsoft.com/en-us/azure/architecture/patterns/cache-aside\"},{\"@type\":\"CreativeWork\",\"name\":\"Scaling Memcache at Facebook (NSDI 2013)\",\"url\":\"https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf\"},{\"@type\":\"CreativeWork\",\"name\":\"SET | Redis Docs\",\"url\":\"https://redis.io/docs/latest/commands/set/\"}],\"dateModified\":\"2027-01-01\",\"datePublished\":\"2026-11-19\",\"description\":\"Cache aside vs write through: which to pick? Choose cache-aside with a short TTL unless users must read their own write. Compare costs and failure cases.\",\"headline\":\"Cache aside vs write through: Pick by your ratio\",\"image\":\"https://api.birchseek.com/m/ophaHpm3wxTQk_XYlLo6R0xy7WP_fiQr.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/cache-aside-vs-write-through#webpage\"},\"keywords\":[\"cache aside vs write through\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/cache-aside-vs-write-through#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"},{\"@id\":\"https://www.wikidata.org/wiki/Q166142\"},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\"},{\"@id\":\"https://www.wikidata.org/wiki/Q756100\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":3008},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"email\":\"contact@cogore.com\",\"image\":{\"@id\":\"https://cogore.com/#logo\"},\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]}],\"legalName\":\"Internet Technology Services LLC\",\"logo\":{\"@id\":\"https://cogore.com/#logo\",\"@type\":\"ImageObject\",\"contentUrl\":\"https://cogore.com/icons/chip-512.png\",\"url\":\"https://cogore.com/icons/chip-512.png\"},\"name\":\"Cogore\",\"sameAs\":[\"https://github.com/zhom/cogore\"],\"url\":\"https://cogore.com/\"}]}"
tags:
  - caching
  - redis
  - cache-aside
  - write-through
  - system design
  - consistency
title: "Cache aside vs write through: Pick by your ratio"
updatedDate: "2027-01-01"
---

**For cache aside vs write through, pick the cheaper design that still passes your targets: cache-aside with a short TTL. Write-through earns its extra write cost only when a user must read their own write immediately. Neither design is consistent on its own, because a failed or racing write can leave a stale value until the TTL expires.**

You're putting Redis in front of a database and must decide what happens to the cache on a write. That decision sets your database load on a cold start, your cache memory bill and how long a user can see old data.

By the end you can pick a design from three inputs: the read-to-write ratio, the freshness requirement after a write, and a capacity check against the database.

> **Key Takeaways**
> - Deleting the key on write narrows the stale window, but a slow reader can still refill the old value after the delete.
> - Write-through doesn't help a cold start: keys that weren't written stay missing until a read loads them.
> - In plain Redis, write-through is application code you write around cache-aside.
> - Write the database first, then touch the cache, so a failure leaves stale data instead of phantom data.

## Cache aside vs write through: which part of the design are you choosing?

Cache aside vs write through is a choice about the write path: cache-aside loads the cache on a miss and usually deletes the key when it writes, while write-through updates the cache and the database together on every write. Teams often pair write-through writes with cache-aside reads.

![Illustration for Cache aside vs write through: which part of the design are you choosing?](/blog/cache-aside-vs-write-through/image-1-df1eb9515678.webp)

Two questions decide a caching design, and they are independent. One is how a value gets into the cache when it is missing. The other is how a write reaches the database.

- Read fill decides who loads the cache on a miss. [Microsoft Learn's Cache-Aside pattern page](https://learn.microsoft.com/en-us/azure/architecture/patterns/cache-aside) describes the approach as loading data on demand into a cache from a data store.
- Write path decides what happens to the cache when the data changes. Cache-aside runs a database UPDATE followed by [DEL on the key](https://redis.io/docs/latest/commands/del/), which removes it. Write-through runs the database write and the cache write as one operation.

So the two combine: writes go through to the cache and the database, and the application still fills a miss on a key that wasn't written.

Write-through doesn't replace that miss logic.

### Where the names come from

Read-through and write-through are features of caching products that expose loader and writer interfaces. You register code, and the cache layer calls it on a miss or on a write.

Plain Redis and Memcached have no such hooks, so in those systems both are application code around cache-aside. "Read-through with Redis" is cache-aside with the miss logic in one helper function.

Write-behind, a third option, acknowledges the write once the cache has it and writes the database later. If the cache node crashes before that flush, the acknowledged writes are gone.

The [system design concepts index](https://cogore.com/learn) has a short page on each part involved, from caches to databases.

Name the design before you compare failure behavior, because each one fails differently: cache-aside with a DEL on write, write-through with a cache write on every update, or a caching product that runs your loader and writer for you.

## Does deleting the key on write stop stale reads?

Deleting the key on write narrows the stale window but doesn't close it, because a slow reader can refill the cache with the old row after the delete. [Microsoft Learn's Cache-Aside page](https://learn.microsoft.com/en-us/azure/architecture/patterns/cache-aside) says as much: "cached data can't always remain consistent with the data store."

Take a key `user:7` whose row holds A, with a writer changing it to B. In this interleaving the reader missed before the write and was slow:

```text
1. Reader misses on user:7, reads A from the database.
2. Writer commits B to the database.
3. Writer runs DEL user:7.
4. Reader runs SET user:7 A.
Result: the database holds B, the cache holds A until the TTL expires.
```

The [Scaling Memcache at Facebook paper](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf) (NSDI 2013) describes this class of bug: "A stale set occurs when a web server sets a value in memcache that does not reflect the latest value that should be cached."

The paper's fix is a lease: a token handed out on a miss that memcached can reject at set time.

Setting the key on write has its own race. Two writers can commit in one order and set the cache in the other:

```text
1. Writer 1 commits B to the database.
2. Writer 2 commits C to the database.
3. Writer 2 runs SET user:7 C.
4. Writer 1 runs SET user:7 B.
Result: the database holds C, the cache holds B for a full TTL.
```

The TTL is the backstop in both cases. [Redis's SET command](https://redis.io/docs/latest/commands/set/) accepts `EX seconds` to "Set the specified expire time, in seconds", so the wrong value ends when the key expires.

Three changes shrink the damage:

- Short TTLs cap how long a wrong value lives, at the price of more misses.
- Leases reject a set from a reader whose key was deleted after its miss.
- Version-checked sets store a row version with the value and refuse to overwrite a newer one. In Redis this takes a script or a transaction instead of a plain `SET`.

Write-through has the same ordering problem. If two writers each update the database and then the cache, steps 3 and 4 above can still swap.

Write-through avoids that swap only if cache and database writes are serialized per key, for example with a per-key lock or one writer queue per key.

## What happens when a write fails in cache-aside and write-through?

A failed write in cache-aside or write-through leaves the cache and the database disagreeing, because each design writes to two stores with no shared transaction.

In cache-aside, the database commits and then the `DEL` fails or is lost (a timeout, or a crash between the two calls). Readers keep getting the old value until the TTL expires.

Write-through has two failure orders:

- The database commits and the cache write fails: the cache is stale, or the call returns an error for a write that did commit.
- The cache write lands first and the database write fails: the cache holds a value that was never committed, so readers see data that doesn't exist.

The order of operations points to the same fix in both designs: write the database first, then touch the cache, so a failure leaves stale data and not phantom data.

Two writes to two stores that can half-fail is the case the [dual write vs outbox comparison](https://cogore.com/vs/dual-write-vs-outbox) covers. An outbox row committed in the same transaction as the data gives a retry worker something to replay until the delete or cache write succeeds.

| Failure | Cache-aside symptom and fix | Write-through symptom and fix |
|---|---|---|
| Cache down | Reads fall through to the database, so its load rises, and the `DEL` fails. Fix: let the TTL bound staleness, and retry the delete from a queue once the cache is back. | Every write errors or slows at the cache hop. Fix: commit to the database first and retry the cache write from a queue, so a cache outage doesn't fail a committed write. |
| Invalidation lost | The old value is served until the TTL expires. Fix: retry the delete from a queue or outbox, and keep the TTL short. | The cache update is lost, so reads return the previous value. Fix: replay the cache write from an outbox. The TTL still bounds the damage. |
| Partial write | The database has the new row and the cache has the old one. Fix: write the database first, then delete. | The cache holds an uncommitted value if it was written first. Fix: write the database first, then the cache. |
| Cold start after deploy | The cache is empty, every read misses, and the database takes the full read load. Fix: warm hot keys before shifting traffic. | Only keys that were written are present, so all other keys miss. Fix: warm keys before shifting traffic. |

The TTL is the last defense against each of these failures, because it's the only mechanism that doesn't depend on a second call succeeding.

A short TTL shrinks the stale window but raises the miss rate, since entries expire sooner and the database serves more reads.

Write-through moves these failures onto the write path, where a cache error can turn into a user-visible error.

## Cache aside vs write through: what does each cost per read and write?

In cache aside vs write through, the bill splits by path: cache-aside charges a miss penalty on the first read after each invalidation, while write-through charges an extra cache write on every write.

| Option | Cost per write | Cost per read |
| --- | --- | --- |
| Cache-aside (DEL on write) | 1 database write + 1 `DEL` | Hit: 1 cache read. First read after the `DEL`: miss + database read + cache fill |
| Write-through | 1 database write + 1 cache `SET` with the full value, inside the write path | Hit on every key that was written, no miss penalty |

A cache-aside write stays cheap because `DEL` carries a key and no payload. The cost moves to the reader.

The first request after the delete pays a cache lookup, a database read and a cache fill in sequence. Add the cache hit latency and the database read latency in ms: that sum is the penalty, paid once per invalidation per key.

Write-through removes that penalty for written keys but makes every writer wait for a second store. The write returns only after the database write and the cache `SET` both finish, so write latency is the sum of the two hops.

Capacity is the other bill. Write-through caches every written row, whether anyone reads it or not.

Suppose 1,000 writes/s hit distinct keys, each value is 2 KB, nobody reads them, and the TTL is 600 s. That leaves 1,000 × 600 = 600,000 entries and about 1.2 GB of memory holding data with no readers. Cache-aside only holds keys that someone actually read.

Cache-aside has one more cost. When a hot key is deleted or expires, every reader that arrives before the first refill misses at the same moment, and all of them query the database.

Leases or request coalescing on the refill limit this to one database read per key. Write-through avoids the burst for keys it wrote, but a key that was never written stays cold until a reader loads it.

You can compare both bills on one set of rates in [Cogore's cache-aside vs write-through comparison](https://cogore.com/vs/cache-aside-vs-write-through).

## Cache-aside vs write-through on one workload: which part saturates?

The database is the part that saturates under both designs, on a cold start and again when half the requests write.

| Criterion | Cache-aside (DEL on write) | Write-through |
| --- | --- | --- |
| Steady state, 90% reads | Passes | Passes, lower database load |
| Read your own write | Stale until TTL if the DEL is lost | Stale until TTL if the cache write fails |
| Cache traffic per write | 1 DEL, no value | 1 SET, full value |
| Entries never read again | Not stored | Held until TTL or eviction |

Every figure in this workload is an assumption of the example, not a measurement. Assume 2,000 req/s with 90% reads and a database that answers 1,000 req/s.

Assume a 90% hit ratio for cache-aside and a 95% hit ratio for write-through in steady state. For the write-heavy case, assume hit ratios of 50% and 90%. Assume also that a user must read their own write within 1 s.

```text
Steady state: 1,800 reads/s + 200 writes/s
cache-aside:    180 misses + 200 writes = 380 req/s  (limit 1,000: pass)
write-through:   90 misses + 200 writes = 290 req/s  (limit 1,000: pass)

Cold start: hit ratio 0
both:          2,000 req/s to a database that answers 1,000 (2x over)

Write-heavy: 1,000 reads/s + 1,000 writes/s
cache-aside (50% hit):   500 + 1,000 = 1,500 req/s  (fail)
write-through (90% hit): 100 + 1,000 = 1,100 req/s  (fail)
```

Both designs pass steady state, so the cheaper one wins, and that's cache-aside: its write path adds no cache SET.

After a successful DEL the next read goes to the database, so cache-aside meets the 1 s target unless the DEL is lost or a slow reader refills the old row. Then the stale value lives until the TTL expires. Write-through holds the new value the moment the write returns and fails only if the cache write does.

A cold start fails both. Write-through doesn't warm keys that were never written, so 2,000 req/s reach a database that answers 1,000.

In the write-heavy case, write-through sends 1,000 SETs/s of full values to the cache, five times the 200 of the first case. If 80% of written keys are never read again (an assumption), 800 entries/s sit in memory until TTL or eviction.

Cache-aside sends 1,000 DELs/s that carry no value and free memory. Both designs still fail, because 1,000 writes/s alone fill the database. No hit ratio changes that, so the fix belongs on the database write path.

- Cache-aside fits read-heavy loads where a short TTL bounds staleness and most written keys aren't read again, or where memory should go only to keys that are read.
- Write-through fits loads where a user must read their own write at once and the written keys are read again soon, provided the extra write latency and the memory for unread entries fit your targets.

Cogore's [cache-aside vs write-through comparison](https://cogore.com/vs/cache-aside-vs-write-through) runs both designs on the same case on a board. For a database that runs out of capacity, [play level 1, Overloaded database](https://cogore.com/play/signal-01).

## Cache aside vs write through: which fits your read-to-write ratio?

The right design for your read-to-write ratio is the cheaper one that still passes your targets, found by testing three questions in order: the ratio, read-your-own-write, and how long a cold or invalidated key can hurt.

**1. Does the ratio keep misses below database capacity?** With cache-aside, the database sees every write plus every miss. When reads far outnumber writes, a `DEL` costs one miss per changed key, and the database stays under its limit.

If misses alone exceed what the database can answer, move to write-through for keys that are re-read right after a write. Write-through doesn't help keys that weren't written.

**2. Must a user read their own write immediately?** If a stale value for a few seconds is a bug (a saved setting, a changed address), write-through puts the new value in the cache as part of the write.

Cache-aside can pass too, if you route that user's next read to the database. That path is cheaper than paying for a cache write on every update.

**3. How long can a key stay cold or stale?** A lost `DEL` leaves the old value until the TTL expires, so the TTL is your bound. A short TTL limits staleness and costs more misses. A long TTL saves reads and widens the window.

Cache-aside with a short TTL is enough when reads dominate and nobody needs to see their own write instantly. Write-through is worth its extra write latency and cache memory when a stale read is a correctness problem.

A combined option also works: write-through on the write path, cache-aside on the read path, so cold keys still load on a miss.

A [URL shortener](https://cogore.com/blog/design-url-shortener) is a read-heavy case. A short link is created once and resolved many times, so cache-aside passes cheaply. The [system design challenges](https://cogore.com/challenges) put trade-offs like this on a board.

## Frequently asked questions

### Cache aside vs write through: which should I use?

Use cache-aside with a short TTL when reads dominate and a brief stale read after a write is acceptable. Choose write-through when a user must read their own write right away and the extra write latency and memory fit your budget.

### Is write-through the same as read-through?

No, they're separate choices: read-through decides how a missing key gets into the cache, and write-through decides how a write reaches the database. Because the two are independent, you can pair write-through with cache-aside reads.

### Can I do write-through with plain Redis?

Yes, as application code: update the database, then SET the key in the same code path. Redis won't call your database for you, so a failure between the two steps needs a retry or a DEL from your code.

### Should I delete or update the cache key on write?

Delete the key, because a SET can leave a wrong value for a full TTL when two writers race. A slow reader can still refill the old row after your DEL. The next read of that key misses the cache and queries the database once.

## Next steps: start with the cheaper design, then test it

- **Today:** write down your read rate, write rate, freshness requirement after a write, and database capacity, in req/s and seconds.
- **This week:** do the capacity arithmetic for steady state and for a cold start. Then set a TTL, which bounds how long a lost invalidation can leave a stale value.
- **Before launch:** rehearse a cache outage and a cold start, and watch what reaches the database.

Ship cache-aside and a short TTL first. Switch a key to write-through only when a user must read their own write and your capacity numbers allow the extra write.

Then play [level 1](https://cogore.com/play/signal-01), the first level, and find which part saturates first. A wrong guess on the board costs nothing.

## Sources

[Cache-Aside pattern - Azure Architecture Center | Microsoft…](https://learn.microsoft.com/en-us/azure/architecture/patterns/cache-aside) · [DEL | Redis Docs](https://redis.io/docs/latest/commands/del/) · [Scaling Memcache at Facebook (NSDI 2013)](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf) · [SET | Redis Docs](https://redis.io/docs/latest/commands/set/)

Facts checked on 18 November 2026 against 4 sources.
