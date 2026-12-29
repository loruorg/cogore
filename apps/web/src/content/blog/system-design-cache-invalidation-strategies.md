---
description: Which system design cache invalidation strategies work? Layer a TTL under delete on write or events so a missed delete lasts one TTL. Compare costs and fixes.
faq:
  - answer: Cache invalidation strategies are the rules that remove or replace cached copies when source data changes. The common ones are TTL expiry, delete on write, event-driven invalidation from a database log, versioned keys, and edge purge or ban. Most designs layer a TTL under a delete, so a missed delete lasts one TTL.
    question: What are the main cache invalidation strategies?
  - answer: A TTL alone is enough only when readers can tolerate the old value for the whole TTL. With a 60 s TTL, a changed price can show its old value for up to 60 s. Keys that expire together also send their reads to the database at once.
    question: Is a TTL enough for cache invalidation?
  - answer: Stale-while-revalidate lets a cache serve a response after it becomes stale, for a number of seconds the origin sets. RFC 5861 adds that the cache should try to revalidate it without blocking, so readers get an answer at cache speed while the refill runs.
    question: What does stale-while-revalidate do?
  - answer: Cache invalidation is hard because its failures are silent and depend on timing. A slow reader can write an old value back after a delete, a lost message leaves a stale key with no error, and a mass purge can send 2,000 req/s to a database that answers 1,000. Our concept pages run these cases.
    question: Why is cache invalidation hard in system design interviews?
image: /blog/system-design-cache-invalidation-strategies/featured-34d14f99bb46.webp
image_alt: "Illustration for System design cache invalidation strategies: Costs"
publishDate: "2026-11-11"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/system-design-cache-invalidation-strategies#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q5015977\",\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\",\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]}],\"datePublished\":\"2026-11-11\",\"description\":\"Which system design cache invalidation strategies work? Layer a TTL under delete on write or events so a missed delete lasts one TTL. Compare costs and fixes.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Cache invalidation strategies are the rules that remove or replace cached copies when source data changes. The common ones are TTL expiry, delete on write, event-driven invalidation from a database log, versioned keys, and edge purge or ban. Most designs layer a TTL under a delete, so a missed delete lasts one TTL.\"},\"name\":\"What are the main cache invalidation strategies?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A TTL alone is enough only when readers can tolerate the old value for the whole TTL. With a 60 s TTL, a changed price can show its old value for up to 60 s. Keys that expire together also send their reads to the database at once.\"},\"name\":\"Is a TTL enough for cache invalidation?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Stale-while-revalidate lets a cache serve a response after it becomes stale, for a number of seconds the origin sets. RFC 5861 adds that the cache should try to revalidate it without blocking, so readers get an answer at cache speed while the refill runs.\"},\"name\":\"What does stale-while-revalidate do?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Cache invalidation is hard because its failures are silent and depend on timing. A slow reader can write an old value back after a delete, a lost message leaves a stale key with no error, and a mass purge can send 2,000 req/s to a database that answers 1,000. Our concept pages run these cases.\"},\"name\":\"Why is cache invalidation hard in system design interviews?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q72588\",\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\",\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q306661\",\"@type\":\"Thing\",\"description\":\"software that caches strings in computer memory, often used for web sites\",\"name\":\"Memcached\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Memcached\",\"https://www.wikidata.org/wiki/Q306661\",\"https://www.google.com/search?kgmid=/m/028hdl\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q105872075\",\"@type\":\"Thing\",\"description\":\"programming pattern that reads/writes data to/from both fast cache and slower storage that may improve performance and safety\",\"name\":\"cache-aside pattern\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q105872075\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8777\",\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q6368\",\"@type\":\"Thing\",\"description\":\"software application for retrieving, presenting, and traversing information resources on the World Wide Web\",\"name\":\"Web browser\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Web_browser\",\"https://www.wikidata.org/wiki/Q6368\",\"https://www.google.com/search?kgmid=/m/082hp\"]}],\"name\":\"System design cache invalidation strategies: Costs\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/0tlgwDBj4UDSmFEZ2tcHRu87criGd373.webp\"},\"url\":\"https://cogore.com/blog/system-design-cache-invalidation-strategies\"},{\"@id\":\"https://cogore.com/blog/system-design-cache-invalidation-strategies#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q5015977\"},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"memcached protocol.txt\",\"url\":\"https://github.com/memcached/memcached/blob/master/doc/protocol.txt\"},{\"@type\":\"CreativeWork\",\"name\":\"Scaling Memcache at Facebook\",\"url\":\"https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf\"},{\"@type\":\"CreativeWork\",\"name\":\"UNLINK | Redis Docs\",\"url\":\"https://redis.io/docs/latest/commands/unlink/\"},{\"@type\":\"CreativeWork\",\"name\":\"EXPIRE | Redis Docs\",\"url\":\"https://redis.io/docs/latest/commands/expire/\"},{\"@type\":\"CreativeWork\",\"name\":\"Client-side caching reference | Redis Docs\",\"url\":\"https://redis.io/docs/latest/develop/reference/client-side-caching/\"},{\"@type\":\"CreativeWork\",\"name\":\"Debezium\",\"url\":\"https://debezium.io/\"},{\"@type\":\"CreativeWork\",\"name\":\"TTL | Redis Docs\",\"url\":\"https://redis.io/docs/latest/commands/ttl/\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9111: HTTP Caching\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9111\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 5861: HTTP Cache-Control Extensions for Stale Content\",\"url\":\"https://www.rfc-editor.org/rfc/rfc5861\"}],\"dateModified\":\"2026-11-11\",\"datePublished\":\"2026-11-11\",\"description\":\"Which system design cache invalidation strategies work? Layer a TTL under delete on write or events so a missed delete lasts one TTL. Compare costs and fixes.\",\"headline\":\"System design cache invalidation strategies: Costs\",\"image\":\"https://api.birchseek.com/m/0tlgwDBj4UDSmFEZ2tcHRu87criGd373.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/system-design-cache-invalidation-strategies#webpage\"},\"keywords\":[\"system design cache invalidation strategies\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/system-design-cache-invalidation-strategies#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q72588\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\"},{\"@id\":\"https://www.wikidata.org/wiki/Q306661\"},{\"@id\":\"https://www.wikidata.org/wiki/Q105872075\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8777\"},{\"@id\":\"https://www.wikidata.org/wiki/Q6368\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":3443},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"scheduling algorithm for network transmissions\",\"name\":\"Token bucket\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Token_bucket\",\"https://www.wikidata.org/wiki/Q386456\",\"https://www.google.com/search?kgmid=/m/046lg1\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"means of interprocess communication in software engineering\",\"name\":\"Message queue\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Message_queue\",\"https://www.wikidata.org/wiki/Q1065525\",\"https://www.google.com/search?kgmid=/m/027jdt\"]},{\"@type\":\"Thing\",\"description\":\"key element of a service-level agreement\",\"name\":\"Service-level objective\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Service-level_objective\",\"https://www.wikidata.org/wiki/Q3480069\",\"https://www.google.com/search?kgmid=/m/041jvf\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"rate-seeking algorithm\",\"name\":\"Exponential backoff\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Exponential_backoff\",\"https://www.wikidata.org/wiki/Q1417920\"]},{\"@type\":\"Thing\",\"description\":\"term used in message queueing\",\"name\":\"Dead letter queue\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Dead_letter_queue\",\"https://www.wikidata.org/wiki/Q17037311\",\"https://www.google.com/search?kgmid=/m/0_t_jh6\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"type of error-detection protocol at the data link layer, and transport layer for TCP\",\"name\":\"Sliding window protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Sliding_window_protocol\",\"https://www.wikidata.org/wiki/Q592860\",\"https://www.google.com/search?kgmid=/m/02x6h0s\"]},{\"@type\":\"Thing\",\"description\":\"force opposing the flow of fluid through pipes\",\"name\":\"Back pressure\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Back_pressure\",\"https://www.wikidata.org/wiki/Q320170\",\"https://www.google.com/search?kgmid=/m/09x4fb\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - cache invalidation
  - system design
  - ttl
  - cache stampede
  - cdn caching
  - stale data
title: "System design cache invalidation strategies: Costs"
---

**For system design cache invalidation strategies, pick a write policy and an invalidation method separately. Layer a TTL under a delete on write or an event, so a missed delete lasts one TTL. The TTL is the backstop, the delete or event is the fast path, and stampede protection guards the refill.**

02:47. A deploy flushes the cache. Hit rate falls to 0 percent. Assume 2,000 req/s now reach a database that answers 1,000 req/s, so half the reads queue or fail.

This failure belongs to anyone who designs or runs a cached read path. Every cost that follows, from refill reads to stampedes, is measured against that same yardstick: 2,000 req/s of reads and a database that answers 1,000 req/s, with the arithmetic shown.

> **Key Takeaways**
> - The hit rate must stay above 1 minus database capacity divided by load, or the database saturates.
> - A delete doesn't stop a slow reader from writing an old value back after the update.
> - A TTL caps staleness at its length and costs one extra read per key per TTL.
> - Browser, CDN and application caches each need their own method.

## What is the difference between a write policy and a cache invalidation method?

A write policy decides when a write reaches the [cache](https://cogore.com/learn/caching) and the database, while an invalidation method decides when a cached copy stops being served. The write policies are write-through, write-around and write-back. The invalidation methods are TTL, delete on write, event-driven, versioned keys, purge, ban and stale-while-revalidate.

![Illustration for What is the difference between a write policy and a cache invalidation method?](/blog/system-design-cache-invalidation-strategies/image-1-f3de984de37d.webp)

```text
Write policy (where a write goes)   Invalidation method (when a copy dies)
write-through                       TTL
write-around                        delete on write
write-back                          event-driven
                                    versioned keys
                                    purge
                                    ban
                                    stale-while-revalidate
```

A design needs one from each column, and the pair sets the cost. Two pairings show the trade-off clearly.

Cache-aside reads with delete on write: the app writes the database, then deletes the key. The write path gains one cache call. The next reader misses and costs one extra database read to refill the key.

If a hot key is deleted while 500 req/s ask for it, every request in that gap can reach the database.

Write-through with a TTL: every write updates the cache and the database before it returns, so the write path waits for two writes in a row. Reads after a write cost nothing extra.

The TTL adds one refill read per key each time it expires. With a 60 s TTL, a live key costs at most 1 database read per 60 s.

The other two policies shift the cost. Write-around sends writes straight to the database, so the first read after a write always misses, and any old cached copy still needs an invalidation method.

Write-back acknowledges the write from the cache and flushes to the database later. It's the shortest write path, and a cache node that dies before the flush loses the write.

Pick the pairing whose extra cost lands on the path that can afford it.

Eviction is a third, separate mechanism. LRU and similar rules drop entries when memory is full. They free space and say nothing about whether the copy that remains is fresh.

## Why does a delete on write still leave stale data in the cache?

A delete on write leaves stale data when a slow reader, which missed the cache before the update, writes its old value back after the delete. Here is the race in order:

```text
t0  Reader misses the cache and reads v1 from the database.
t1  Writer updates the row to v2.
t2  Writer deletes the key. The cache is empty, which looks correct.
t3  Reader, slowed by GC, the network or a loaded database, sets v1.
    The cache serves v1 until the TTL ends or the next write.
```

The delete worked at t2. The set at t3 carried a value read before the update, and the cache had no way to know.

The [memcached protocol notes](https://github.com/memcached/memcached/blob/master/doc/protocol.txt) describe the command as "explicit deletion of items": it removes what exists now and says nothing about a set that arrives later.

The window between t0 and t3 widens as the database slows. If a read takes 5 ms when idle and 800 ms when saturated, the window is 160 times wider, so the race gets more likely under heavy load.

The paper ["Scaling Memcache at Facebook"](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf) documents this case. It defines the failure: "A stale set occurs when a web server sets a stale value in memcache that does not reflect the latest value that should be cached."

The paper's fix is a lease: "The lease is a 64-bit token bound to the specific key the client originally requested." With the token, "memcached can verify and determine whether the data should be stored and thus arbitrate concurrent writes."

Three fixes close the race, each with a cost:

- Leases: the cache server must issue and check tokens, and clients must send them back on every refill.
- A TTL on every refill: stale v1 lives at most one TTL, at the cost of one extra database read per key each TTL period. In memcached, an expiration time of 0 means "the item never expires", so set it explicitly.
- A version check on set: the cache rejects a set whose version is older than the stored one. This needs a version column and a cache that supports a conditional set.

Stack the TTL under either of the other two. Then the rare race that slips through lasts one TTL.

## How do TTL, delete on write, event-driven and versioned-key invalidation work?

TTL, delete on write, event-driven and versioned-key invalidation each remove stale data in a different way, and each one breaks in a different way.

| | TTL | Delete on write | Event-driven | Versioned keys |
| --- | --- | --- | --- | --- |
| Who removes the stale copy | Cache clock | Writer | Message consumer | Nobody, old key goes unread |
| Added cost | Refill reads | Second write | Message pipeline | Version lookup per read |
| Fails when | Data changes before expiry | Delete lost or raced | Message lost, late, reordered | Version pointer stale |
| Staleness bound | One TTL | Until next refill or TTL | Message lag | Until pointer updates |

### TTL

The [Redis EXPIRE documentation](https://redis.io/docs/latest/commands/expire/) says keys are expired in two ways: a passive way and an active way. The [Redis TTL command](https://redis.io/docs/latest/commands/ttl/) reports the time a key has left.

A TTL costs refill reads, one per key per TTL. It fails by serving stale data for up to the full TTL when the data changes before expiry.

### Delete on write

The writer updates the row, then removes the key. The [Redis UNLINK documentation](https://redis.io/docs/latest/commands/unlink/) says UNLINK is like DEL, but it reclaims memory in a different thread, so it doesn't block, while DEL does.

If 5 percent of 2,000 req/s are writes, 100 deletes/s join the write path, each a cache round trip. It fails when the delete is lost, or when a slow reader writes the old value back after it.

### Event-driven

[Redis server-assisted client-side caching](https://redis.io/docs/latest/develop/reference/client-side-caching/) works by having the server remember which keys a client read and send invalidation messages when the same keys are modified.

Change data capture moves the work off the writer. [Debezium](https://debezium.io/) is an open source platform for change data capture that lets apps respond to row-level changes committed to the database.

A consumer of those changes deletes the key, so the writer never touches the cache. The cost is a message pipeline and its lag, and it fails through a lost, late or reordered message.

### Versioned keys

The key carries a version or content hash, such as `user:42:v7`. A write bumps the version, so readers ask for `v8` and never see `v7`. The old key ages out by TTL or eviction.

Each read pays a lookup for the current version, and dead keys hold memory. A stale version pointer sends readers to old data.

### When each method fits

TTL, delete on write and event-driven invalidation work as layers of one design, with the TTL bounding the damage when a delete or message goes missing.

- TTL: data that tolerates a known delay, and the backstop under every other method.
- Delete on write: a single service that owns both the write and the cache.
- Event-driven: several writers or services that change the same rows.
- Versioned keys: values that must never mix versions, such as built assets or config.

## What happens to the database when a hot key or the whole cache is invalidated?

When a hot key or the whole cache is invalidated, reads that the cache used to answer land on the database, and the database saturates if that load exceeds what it answers. Assume 2,000 req/s of reads and a database that answers 1,000 req/s.

```text
Database load = load x (1 - hit rate)

hit rate 95%:  2,000 x 0.05 =   100 req/s  (10% of 1,000)
hit rate 50%:  2,000 x 0.50 = 1,000 req/s  (exactly full)
hit rate  0%:  2,000 x 1.00 = 2,000 req/s  (2x capacity)

Hot key, assumed 500 req/s, refill 50 ms:
500 x 0.05 = 25 reads for the same row at once
```

After a mass purge the hit rate drops to 0 percent, so 2,000 req/s reach a database that answers 1,000. The database saturates first.

Queues grow, timeouts fire, and clients retry, which adds load on top of the 2,000 req/s. Below a 50 percent hit rate, this database can't keep up.

A single hot key fails on a smaller scale. If it expires while 500 req/s ask for it and one refill takes 50 ms, about 25 readers miss together and all run the same query for the same row.

Each fix has a cost:

- Request coalescing or a lock: one reader refills and the others wait. The wait adds up to one refill time to those reads, and a lock holder that crashes needs a lock timeout.
- TTL jitter: add a random offset so keys don't expire together. Assume an offset of 0 to 30 seconds; staleness then varies by up to that offset.
- Stale-while-revalidate: serve the old value while one request refreshes it. Readers can see data older than the TTL for the length of the refresh.
- Leases: the [memcache paper from Facebook](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf) says, "We introduce a new mechanism we call leases to address two problems: stale sets and thundering herds." The cache hands one reader a token to refill the key. Readers without a token wait or retry, and a token that expires lets the next reader take over.
- Warming: load hot keys before traffic arrives. It costs extra database reads and needs a list of which keys are hot.

## What if the invalidation itself fails, and why does a TTL still matter?

When the invalidation path fails, the cache keeps serving an old value and no error appears anywhere, so a TTL (time to live, an expiry set on each key) is the backstop that ends the staleness.

The invalidation path fails in three ways:

- The delete fails after the commit. The row is updated, then the delete call times out or the cache node is down. The write succeeded, so the caller sees success.
- An event is lost, late or reordered. A dropped message never deletes the key. A late one leaves stale data for the length of the lag, and a reordered one applies an older state after a newer one.
- A dual write lands only one of its two writes. Writing the database then the cache, or the reverse, is two separate operations. If the process dies between them, one store holds the new value and the other holds the old.

Each failure has a fix:

- Retry the delete from a durable record. Save the key to delete in a table or queue and retry until it succeeds. The cost is extra write-path latency.
- Drive invalidation from the database log. Change data capture (CDC) reads committed changes from the log and publishes them, so the application makes no second write. The cost is lag between commit and delete. That lag is the window where readers can still see the old value.
- Use an outbox. The outbox pattern writes the change and an outbox row in one database transaction, and a relay publishes the row later. Dual write against outbox is a choice between two writes that can split and one write that can't.

A TTL on every key means a missed delete lasts at most one TTL. The price is refill reads. Assume 10,000 hot keys:

```text
TTL  60 s: 10,000 keys / 60 s  = about 167 database reads/s
TTL 300 s: 10,000 keys / 300 s = about 33 database reads/s
```

The 300 s TTL cuts refill reads to a fifth, but stale data can live five times longer, up to 300 s instead of 60 s.

Pick the TTL from the staleness the data can tolerate, then check that the refill reads fit the database's capacity.

## Which cache layer uses which invalidation method?

Each cache layer gets its own invalidation method, because the origin can reach some layers and cannot reach others.

| Layer | Methods that work | What can't be done |
| --- | --- | --- |
| Browser | `Cache-Control` freshness and validation, versioned URLs, short `max-age` | Delete a stored copy from the origin |
| CDN or edge | Purge by URL or key, ban by expression, surrogate keys or cache tags, stale-while-revalidate, stale-if-error | Reach the browsers downstream |
| Application cache | TTL, delete on write, events, versioned keys | Fix copies already held by the CDN or browser |

In the browser, freshness and validation rules come from [RFC 9111](https://www.rfc-editor.org/rfc/rfc9111), which says it "defines HTTP caches and the associated header fields that control cache behavior or indicate cacheable response messages."

The origin can't delete a stored copy on a user's device. Ship assets under versioned URLs (`app.4f2a9c.js`) and give the HTML a short `max-age`.

At the edge, a purge removes one object or a group by URL or key. A ban matches cached objects by an expression, such as a header or a URL pattern. Surrogate keys or cache tags let one purge remove a group.

If you cache 40 product pages under `/products/`, a purge of `/products/17` drops one page. A ban on the pattern `^/products/` drops all 40, and the next 40 first requests reach the origin together.

[RFC 5861](https://www.rfc-editor.org/rfc/rfc5861) "defines two independent HTTP Cache-Control extensions that allow control over the use of stale responses by caches." They are stale-while-revalidate and stale-if-error:

```text
Cache-Control: max-age=60, stale-while-revalidate=30
```

This header serves the object as fresh for 60 s, then serves it stale for up to 30 s while one request refreshes it. The origin sees one refresh instead of a burst.

You control the application cache directly, so TTLs, deletes on write, events and versioned keys all work there.

## Which system design cache invalidation strategies fit your data and staleness tolerance?

Choose the method per data type from its staleness limit, because each type pays a different cost and fails in a different way.

| Data and staleness limit | Method | Cost | Failure mode |
| --- | --- | --- | --- |
| Price or stock count, 15 s | Delete on write or event, plus 15 s TTL | Write-path latency, up to 667 reads/s | Lost delete stays stale up to 15 s |
| User profile, 5 minutes | Delete on write, plus 300 s TTL | Up to 33 reads/s | Lost delete stays stale up to 300 s |
| Catalog listing, 60 s | TTL with jitter and stale-while-revalidate | Up to 167 reads/s | Keys expire together without jitter |
| Static assets at the CDN | Versioned URLs, 1 year max-age | Build step renames files | A cached page links to the old URL |
| Permission or security data, 30 s | Event plus 30 s TTL, never TTL alone | Up to 333 reads/s | Lost event stays stale up to 30 s |
| Counters and aggregates, 20 s | TTL only | Up to 500 reads/s | Count lags up to 20 s |

The read figures assume 10,000 keys, each read at least once per TTL. In the worst case every key refills once per TTL, so extra database reads per second equal keys divided by TTL.

```text
10,000 keys / 15 s  = 667 reads/s
10,000 keys / 300 s =  33 reads/s
10,000 keys / 60 s  = 167 reads/s
10,000 keys / 30 s  = 333 reads/s
10,000 keys / 20 s  = 500 reads/s
```

A shorter TTL buys freshness and costs database reads. A 15 s TTL on stock counts costs 667 reads/s, while a 300 s TTL on profiles costs 33.

Where a delete or event exists, it is the fast path, and the TTL bounds a lost delete. Permission data never relies on a TTL alone, because a revoked right would stay valid for the full TTL, and 30 s is the limit.

Static assets don't need a purge. A new file gets a new URL, so the old copy can stay cached for a year without harm.

Counters use a TTL only. With no delete or event, there is no invalidation path to fail, and the count is at most 20 s old.

The best fit for each pairing:

- Delete or event plus a short TTL: data that must be fresh within seconds, such as stock and permissions.
- Delete on write plus a longer TTL: data that one owner edits and that tolerates minutes, such as profiles.
- TTL with jitter and stale-while-revalidate: shared listings where 60 s of lag is fine.
- Versioned URLs: files that change only when you ship.
- TTL only: aggregates that can lag.

Choose the cheapest design that meets the staleness limit. Many designs pass, and a design that adds events to a 20 s counter pays for freshness nobody asked for.

## Frequently asked questions

### What are the main cache invalidation strategies?

Cache invalidation strategies are the rules that remove or replace cached copies when source data changes. The common ones are TTL expiry, delete on write, event-driven invalidation from a database log, versioned keys, and edge purge or ban.

### Is a TTL enough for cache invalidation?

A TTL alone is enough only when readers can tolerate the old value for the whole TTL. With a 60 s TTL, a changed price can show its old value for up to 60 s, and keys that expire together send their reads to the database at once.

### What does stale-while-revalidate do?

Stale-while-revalidate lets a cache serve a response after it becomes stale, for a number of seconds the origin sets. [RFC 5861](https://www.rfc-editor.org/rfc/rfc5861) adds that the cache should try to revalidate it without blocking, so readers get an answer at cache speed while the refill runs.

### Why is cache invalidation hard in system design interviews?

Cache invalidation is hard because its failures are silent and depend on timing. A slow reader can write an old value back after a delete, a lost message leaves a stale key with no error, and a mass purge can send 2,000 req/s to a database that answers 1,000.

## What should you do next with system design cache invalidation strategies?

Today: put a TTL on every cached key and add jitter, a random offset of a few percent, so keys written together don't all expire together.

This week: list every delete or event that has no TTL behind it. Then measure your own system. After a full purge, the hit rate is 0 percent, so database reads/s equal your full read load. Compare that number with what the database answers.

This month: add refill coalescing for hot keys, so one reader refills the key while the others wait. Then pick a method for each data type from its staleness limit and the refill reads it costs.

For system design cache invalidation strategies, the quickest practice is to [play the first level](https://cogore.com/play/signal-01). Place parts on the board, run the deterministic simulation and fix what breaks until the targets pass. If a run fails, change one part and run it again.

## Sources

[memcached protocol.txt](https://github.com/memcached/memcached/blob/master/doc/protocol.txt) · [Scaling Memcache at Facebook](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf) · [EXPIRE | Redis Docs](https://redis.io/docs/latest/commands/expire/) · [TTL | Redis Docs](https://redis.io/docs/latest/commands/ttl/) · [UNLINK | Redis Docs](https://redis.io/docs/latest/commands/unlink/) · [Client-side caching reference | Redis Docs](https://redis.io/docs/latest/develop/reference/client-side-caching/) · [Debezium](https://debezium.io/) · [RFC 5861: HTTP Cache-Control Extensions for Stale Content](https://www.rfc-editor.org/rfc/rfc5861). Every other source is linked where the article cites it.
