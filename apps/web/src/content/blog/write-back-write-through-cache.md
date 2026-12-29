---
description: Write back vs write through cache? Write-through acks after the store has the write; write-back acks from cache and can lose it. Compare the database load.
faq:
  - answer: Write allocate and no-write-allocate are policies that decide what happens on a write miss, specifically whether the block loads into the cache first. Write-through and write-back decide what happens on a write hit, meaning whether the store updates now or later. The two choices are independent, so a design should state both.
    question: What are write allocate and no-write-allocate?
  - answer: "An NVMe drive makes write-back caching safe only if the device protects its volatile write cache or has power-loss protection. Without either, acknowledged writes sitting in the drive's cache can vanish on power loss, even though the drive already reported them as written."
    question: Does an NVMe drive make write-back caching safe?
  - answer: "Belady's anomaly belongs to FIFO page replacement, so it is not a cache write policy problem. LRU, FIFO and random are replacement policies, and none of them sets write policy. Write policy covers write-through versus write-back on a hit and write allocate versus no-write-allocate on a miss."
    question: "Is Belady's anomaly a cache write policy problem?"
image: /blog/write-back-write-through-cache/featured-8c3961cb49fc.webp
image_alt: Illustration for How to pick write-back vs write-through cache
publishDate: "2026-12-05"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/write-back-write-through-cache#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q5300\",\"@type\":\"Thing\",\"description\":\"central computer component that executes instructions\",\"name\":\"Central processing unit\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Central_processing_unit\",\"https://www.wikidata.org/wiki/Q5300\",\"https://www.google.com/search?kgmid=/m/01lr2\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q17157198\",\"@type\":\"Thing\",\"description\":\"logical interface for accessing non-volatile storage over the PCIe bus\",\"name\":\"NVM Express\",\"sameAs\":[\"https://en.wikipedia.org/wiki/NVM_Express\",\"https://www.wikidata.org/wiki/Q17157198\",\"https://www.google.com/search?kgmid=/m/0gh81x3\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-05\",\"description\":\"Write back vs write through cache? Write-through acks after the store has the write; write-back acks from cache and can lose it. Compare the database load.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Write allocate and no-write-allocate are policies that decide what happens on a write miss, specifically whether the block loads into the cache first. Write-through and write-back decide what happens on a write hit, meaning whether the store updates now or later. The two choices are independent, so a design should state both.\"},\"name\":\"What are write allocate and no-write-allocate?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"An NVMe drive makes write-back caching safe only if the device protects its volatile write cache or has power-loss protection. Without either, acknowledged writes sitting in the drive's cache can vanish on power loss, even though the drive already reported them as written.\"},\"name\":\"Does an NVMe drive make write-back caching safe?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Belady's anomaly belongs to FIFO page replacement, so it is not a cache write policy problem. LRU, FIFO and random are replacement policies, and none of them sets write policy. Write policy covers write-through versus write-back on a hit and write allocate versus no-write-allocate on a miss.\"},\"name\":\"Is Belady's anomaly a cache write policy problem?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q5295\",\"@type\":\"Thing\",\"description\":\"form of computer data storage\",\"name\":\"Random-access memory\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Random-access_memory\",\"https://www.wikidata.org/wiki/Q5295\",\"https://www.google.com/search?kgmid=/g/11gbxcrvbg\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1781199\",\"@type\":\"Thing\",\"description\":\"in computer storage, the phenomenon in which having more page frames can cause more page faults for first-in first-out page replacement algorithm\",\"name\":\"Bélády's anomaly\",\"sameAs\":[\"https://en.wikipedia.org/wiki/B%C3%A9l%C3%A1dy%27s_anomaly\",\"https://www.wikidata.org/wiki/Q1781199\",\"https://www.google.com/search?kgmid=/m/08xvwk\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]}],\"name\":\"How to pick write-back vs write-through cache\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/BAMtFD0k46HSTstyVGzmMlN_4w4xbzNK.webp\"},\"url\":\"https://cogore.com/blog/write-back-write-through-cache\"},{\"@id\":\"https://cogore.com/blog/write-back-write-through-cache#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q5300\"},{\"@id\":\"https://www.wikidata.org/wiki/Q17157198\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Write-Ahead Logging (WAL)\",\"url\":\"https://www.postgresql.org/docs/current/wal-intro.html\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-05\",\"description\":\"Write back vs write through cache? Write-through acks after the store has the write; write-back acks from cache and can lose it. Compare the database load.\",\"headline\":\"How to pick write-back vs write-through cache\",\"image\":\"https://api.birchseek.com/m/BAMtFD0k46HSTstyVGzmMlN_4w4xbzNK.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/write-back-write-through-cache#webpage\"},\"keywords\":[\"write back vs write through cache\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/write-back-write-through-cache#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q5295\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1781199\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1262},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - write-back cache
  - write-through cache
  - caching
  - system design
  - database load
title: How to pick write-back vs write-through cache
updatedDate: "2026-12-27"
---

**In write back vs write through cache, write-through acknowledges after the store has the write, paying its latency every time. Write-back acknowledges from the cache and flushes later, so the cache holds the only current copy and a crash loses acknowledged writes. Write-around bypasses the cache on writes and sends them straight to the store.**

The write policy decides two things for a service that writes through a cache: whether the database keeps up with the write rate, and which acknowledged writes vanish when a cache node restarts. It trades write latency and database load against a loss window.

After reading, you'll be able to pick a policy per workload and check whether your database survives each one.

> **Key Takeaways**
> - Write-back cuts store load only when writes repeat on the same key or block, so the cache coalesces them.
> - With all-unique keys, the flush rate equals the write rate, so write-back cuts nothing.
> - A write-ahead log, replicated cache or bounded flush interval caps the loss window, and each one costs latency, money or coalescing.
> - Durability-critical writes, such as payments, need write-through or a log write before the acknowledgment.

## Write back vs write through cache: what is the difference?

In write back vs write through cache, the two policies differ in when a write is acknowledged. That decides where the latest copy lives. Write-through acknowledges a write only after the backing store has it, so every write pays the store's latency.

The gain is that the store always holds the latest copy. Write-back acknowledges once the cache has the write and flushes later, so the cache holds the only up-to-date copy until the flush.

Both policies apply to write hits, where the key or block is already cached. Write allocate and no-write-allocate apply to write misses: they decide whether the missing entry is loaded into the cache before the write.

Write-around sends writes straight to the backing store. That's why the first read of that data is a cold miss.

On a CPU, take a core that stores to an address already in its cache. With write-through, the store also goes to RAM. With write-back, only the cache line changes, and RAM gets the new value later.

In a service, take a call that sets a key in Redis, with the cache layer owning the database write. With write-through, the call returns after the database confirms. With write-back, it returns once Redis has the value, and if that node dies before the flush, the acknowledged write is gone.

The [system design concept pages](https://cogore.com/learn) cover caching and the parts around it.

## How many writes reach the database under each policy?

Write-through sends every write to the database, while write-back sends only what its flush emits, which depends on how often keys repeat.

| Criterion | Write-through | Write-back |
| --- | --- | --- |
| Acknowledged after | Store has it | Cache has it |
| 100 hot keys, 2,000 writes/s | 2,000 writes/s | 100 writes/s at most |
| 2,000 unique keys/s | 2,000 writes/s | 2,000 writes/s |
| Failure mode | Store latency on every write | Unflushed writes lost; flush falls behind |

Assume 2,000 writes/s arrive at a database that answers 1,000 writes/s.

```text
Assumptions: 2,000 writes/s in, database capacity 1,000 writes/s
Write-through:            2,000 / 1,000 = 2x capacity
Write-back, 100 hot keys, flush 1/s:  at most 100 writes/s = 0.1x capacity
Write-back, 2,000 unique keys/s:      2,000 writes/s = 2x capacity
```

Write-through writes to the cache and to the store before it acknowledges. Each write waits for a database round trip, and the database sees all 2,000 writes/s. At 2x capacity, the queue grows. Requests time out.

Write-back coalesces. If 100 hot keys are overwritten many times between flushes, the flush sends one write per key, so at most 100 writes/s reach the database.

With 2,000 unique keys/s, there's nothing to merge. The flush sends 2,000 writes/s.

Write-back fails in its own way. If the flush rate drops below the incoming rate, the dirty set grows, and the window of acknowledged writes a crash would lose grows with it.

Write-through suits writes that must survive a cache crash, at a rate the store can absorb. Write-back suits repeated writes to few keys, such as counters, where losing one flush interval is acceptable.

## Which cache write policy fits your workload?

Read-heavy services and payments fit write-through, while bursts and hot counters that can lose a short window fit write-back with a bounded flush.

| Workload | Policy | Latency | Durability and failure behavior |
| --- | --- | --- | --- |
| Read-heavy | Write-through or write-around | Writes are rare, so write latency barely shows | The store holds every write; the policy matters little |
| Bursty writes | Write-back with a bounded flush interval | Cache-speed acknowledgments during the burst | Loss window equals the flush interval; the flush can fall behind |
| Hot key counters | Write-back | Cache-speed acknowledgments | Coalescing pays most; a crash loses unflushed increments |
| Durability-critical writes, such as payments | Write-through, or a log before the ack | Pays the store or log write on every write | No acknowledged write is lost |

PostgreSQL defers data file writes safely. [PostgreSQL's WAL documentation](https://www.postgresql.org/docs/current/wal-intro.html) says changes to data files "must be written only after those changes have been logged". A commit needs only the log flushed, not every data file the transaction changed.

Each write-back mitigation buys durability with something else:

- Write-ahead log: adds a log write before the ack.
- Replicated cache: adds a second node to run and pay for.
- Acknowledge after replication: adds a network round trip to every write.
- Bounded flush interval: caps the loss window but reduces coalescing, so more writes reach the store.

It's cheaper to use write-back only where the data can tolerate a loss window. Coalescing cuts store load, so the database can be smaller and cost less.

If the data can't tolerate a loss, keep write-through and size the database for every write. For the read side, see the [cache-aside vs write-through comparison](https://cogore.com/vs/cache-aside-vs-write-through).

## Frequently asked questions

### What are write allocate and no-write-allocate?

They decide what happens on a write miss: whether the block loads into the cache first. Write-through and write-back decide what happens on a write hit: whether the store updates now or later. The two choices are independent, so state both when you describe a cache.

### Does an NVMe drive make write-back caching safe?

Only if the device protects its volatile write cache or has power-loss protection. Otherwise, acknowledged writes in the drive's cache can vanish on power loss.

### Is Belady's anomaly a cache write policy problem?

Belady's anomaly belongs to FIFO page replacement, not to write policy. LRU, FIFO and random are replacement policies, and none of them sets write policy.

## Test write back vs write through cache on a board

Run the same write load against both designs and watch which part saturates: the database under write-through, or the flush backlog under write-back.

Before you pick a policy for real data, measure how often keys repeat between flushes and how long a loss window that data can survive. The [write-back vs write-through comparison](https://cogore.com/vs/write-back-vs-write-through) puts both designs side by side.

[Play level 1](https://cogore.com/play/signal-01) to practice finding the bottleneck on a first board, then choose your next level on the [level map](https://cogore.com/map).

## Sources

[PostgreSQL Documentation: Write-Ahead Logging (WAL)](https://www.postgresql.org/docs/current/wal-intro.html)

Facts checked on 2 December 2026 against 1 source.
