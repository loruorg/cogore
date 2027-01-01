---
description: What is the system design hot key problem solution? Copy reads with caches or replicas, split writes into shards, and size each fix. Learn which one fits.
faq:
  - answer: Match the fix to the access pattern. For read hot keys, copy the value with local caches, replicas or suffixed copies, and coalesce requests on expiry. For write hot keys, use sharded counters, batching or a queue buffer. Detect the key first, then size copies from req/s.
    question: How do you solve the hot key problem in system design?
  - answer: "Consistent hashing alone does not fix a hot key, because each single key still maps to one node. It spreads different keys across nodes, but ten nodes still send all of a hot key's traffic to one of them. Only copies or shards, each with its own name, spread that load."
    question: Does consistent hashing fix a hot key?
  - answer: "Run redis-cli with the --hotkeys option to find hot keys in Redis, which only works under an LFU maxmemory policy. Then read a suspect key's counter with OBJECT FREQ. The scan walks the keyspace, so run it against a replica or off peak."
    question: How do I find hot keys in Redis?
  - answer: A hot key is one key with too much traffic, while a hot partition is a partition overloaded by any mix of keys. In DynamoDB, adaptive capacity helps within its documented limits, but one very hot item still needs key design.
    question: What is the difference between a hot key and a hot partition?
  - answer: "In an interview, say whether the key is read or written, then show the arithmetic: 50,000 req/s against a 10,000 req/s node needs at least 5 copies, plus headroom. Name the cost, such as stale reads or N reads per exact count."
    question: How do I answer the hot key follow-up in an interview?
publishDate: "2026-10-30"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/hot-key-problem-solution#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\",\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]}],\"dateModified\":\"2027-01-01\",\"datePublished\":\"2026-10-30\",\"description\":\"What is the system design hot key problem solution? Copy reads with caches or replicas, split writes into shards, and size each fix. Learn which one fits.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Match the fix to the access pattern. For read hot keys, copy the value with local caches, replicas or suffixed copies, and coalesce requests on expiry. For write hot keys, use sharded counters, batching or a queue buffer. Detect the key first, then size copies from req/s.\"},\"name\":\"How do you solve the hot key problem in system design?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Consistent hashing alone does not fix a hot key, because each single key still maps to one node. It spreads different keys across nodes, but ten nodes still send all of a hot key's traffic to one of them. Only copies or shards, each with its own name, spread that load.\"},\"name\":\"Does consistent hashing fix a hot key?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Run redis-cli with the --hotkeys option to find hot keys in Redis, which only works under an LFU maxmemory policy. Then read a suspect key's counter with OBJECT FREQ. The scan walks the keyspace, so run it against a replica or off peak.\"},\"name\":\"How do I find hot keys in Redis?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A hot key is one key with too much traffic, while a hot partition is a partition overloaded by any mix of keys. In DynamoDB, adaptive capacity helps within its documented limits, but one very hot item still needs key design.\"},\"name\":\"What is the difference between a hot key and a hot partition?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"In an interview, say whether the key is read or written, then show the arithmetic: 50,000 req/s against a 10,000 req/s node needs at least 5 copies, plus headroom. Name the cost, such as stale reads or N reads per exact count.\"},\"name\":\"How do I answer the hot key follow-up in an interview?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q183427\",\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q306661\",\"@type\":\"Thing\",\"description\":\"software that caches strings in computer memory, often used for web sites\",\"name\":\"Memcached\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Memcached\",\"https://www.wikidata.org/wiki/Q306661\",\"https://www.google.com/search?kgmid=/m/028hdl\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1757218\",\"@type\":\"Thing\",\"description\":\"hashing technique\",\"name\":\"Consistent hashing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Consistent_hashing\",\"https://www.wikidata.org/wiki/Q1757218\",\"https://www.google.com/search?kgmid=/m/07crkq\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\",\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q5015984\",\"@type\":\"Thing\",\"description\":\"parallel computing failure\",\"name\":\"Cache stampede\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_stampede\",\"https://www.wikidata.org/wiki/Q5015984\",\"https://www.google.com/search?kgmid=/m/0hn8xj0\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q3884\",\"@type\":\"Organization\",\"description\":\"American multinational technology company\",\"name\":\"Amazon\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_(company)\",\"https://www.wikidata.org/wiki/Q3884\",\"https://www.google.com/search?kgmid=/m/0mgkg\"]}],\"name\":\"System design hot key problem solution: Fixes\",\"url\":\"https://cogore.com/blog/hot-key-problem-solution\"},{\"@id\":\"https://cogore.com/blog/hot-key-problem-solution#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Redis Cluster specification\",\"url\":\"https://redis.io/docs/latest/operate/oss_and_stack/reference/cluster-spec/\"},{\"@type\":\"CreativeWork\",\"name\":\"Best practices for designing and using partition keys effectively\",\"url\":\"https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/bp-partition-key-design.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Play level 1: Overloaded database\",\"url\":\"https://cogore.com/play/signal-01\"},{\"@type\":\"CreativeWork\",\"name\":\"OBJECT FREQ | Redis Docs\",\"url\":\"https://redis.io/docs/latest/commands/object-freq/\"},{\"@type\":\"CreativeWork\",\"name\":\"Using write sharding to distribute workloads evenly in your DynamoDB table\",\"url\":\"https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/bp-partition-key-sharding.html\"},{\"@type\":\"CreativeWork\",\"name\":\"INCR | Redis Docs\",\"url\":\"https://redis.io/docs/latest/commands/incr/\"},{\"@type\":\"CreativeWork\",\"name\":\"Scaling Memcache at Facebook (NSDI 2013)\",\"url\":\"https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf\"},{\"@type\":\"CreativeWork\",\"name\":\"Redis CLI | Redis Docs\",\"url\":\"https://redis.io/docs/latest/develop/tools/cli/\"},{\"@type\":\"CreativeWork\",\"name\":\"DynamoDB burst and adaptive capacity\",\"url\":\"https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/burst-adaptive-capacity.html\"}],\"dateModified\":\"2027-01-01\",\"datePublished\":\"2026-10-30\",\"description\":\"What is the system design hot key problem solution? Copy reads with caches or replicas, split writes into shards, and size each fix. Learn which one fits.\",\"headline\":\"System design hot key problem solution: Fixes\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/hot-key-problem-solution#webpage\"},\"keywords\":[\"system design hot key problem solution\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/hot-key-problem-solution#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q183427\"},{\"@id\":\"https://www.wikidata.org/wiki/Q306661\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1757218\"},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\"},{\"@id\":\"https://www.wikidata.org/wiki/Q5015984\"},{\"@id\":\"https://www.wikidata.org/wiki/Q3884\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":3316},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"email\":\"contact@cogore.com\",\"image\":{\"@id\":\"https://cogore.com/#logo\"},\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]}],\"legalName\":\"Internet Technology Services LLC\",\"logo\":{\"@id\":\"https://cogore.com/#logo\",\"@type\":\"ImageObject\",\"contentUrl\":\"https://cogore.com/icons/chip-512.png\",\"url\":\"https://cogore.com/icons/chip-512.png\"},\"name\":\"Cogore\",\"sameAs\":[\"https://github.com/zhom/cogore\"],\"url\":\"https://cogore.com/\"}]}"
tags:
  - system design
  - hot keys
  - caching
  - sharded counters
  - redis
  - cache stampede
title: "System design hot key problem solution: Fixes"
updatedDate: "2027-01-01"
---

**The system design hot key problem solution depends on the access pattern: copy reads (local or near caches, replicas, suffixed copies, request coalescing) and split writes (sharded counters, batching, queue buffering). Size either fix as hot-key req/s divided by safe per-node req/s. Adding nodes or consistent hashing won't spread one key, because it lives on one node.**

02:47. One key takes a large share of traffic. One node is at its limit, p99 is climbing, and the other nodes are idle. The pager is loud.

You're the engineer on call, or you're preparing for the hot key follow-up. You need to find the key, size the fix as key req/s against node capacity, and pick the cheapest design that passes.

> **Key Takeaways**
> - Round copies or shards up with ceil(), and set the safe per-node rate below 100% of capacity.
> - Splitting a write key into N shards cuts writes per shard to 1/N, but exact reads cost N; a delayed count avoids that.
> - A cached hot read can stampede at expiry; jittered TTL, coalescing or early refresh prevent it.
> - Average cluster load stays flat, so detect with per-node load and per-key frequency.

## Why does one hot key overload a single node?

One hot key overloads a single node because the key maps to exactly one partition or node, so that node's capacity caps the key's throughput. A hot key is a single key that receives a disproportionate share of reads or writes. Fixes copy the key for reads or split it for writes.

A hash function works like a mail sorter. It reads the address (the key name) and always drops the letter in the same box. Different addresses spread across the boxes, but one busy address still fills one box.

Redis Cluster follows the same rule. It also says "Every node in a Redis Cluster is responsible for a subset of the hash slots."

Each key belongs to one partition. Each partition belongs to one node.

Assume one node can serve 50,000 req/s and a single key receives 80,000 req/s. That node saturates at 50,000 req/s, queues the rest and drives p99 up, while the other 5 nodes of a 6-node cluster stay quiet.

Going to 12 nodes changes which node owns which slots. The 80,000 req/s still land on one of them.

Adding nodes moves the other keys around, and this key keeps a single owner. Hashing and sharding balance many keys of similar weight, which is a [shard key choice](https://cogore.com/learn/shard-key-choice) problem. They can't divide the traffic of one key.

Managed stores follow the same shape. The [DynamoDB developer guide](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/bp-partition-key-design.html) advises "Design your application for uniform activity across all logical partition keys in the Table and its secondary indexes." The node that owns a hot key overloads while the rest of the system sits almost idle.

## What does a hot key do to one node at 02:47?

A hot key at 02:47 saturates the one node that owns it while the rest of the cluster idles. Assume 5 nodes, each able to serve C = 10,000 req/s, with 1,000 req/s of ordinary traffic per node.

One key arrives at H = 15,000 req/s. The safe target is 65% utilization.

```text
hot node offered load = 15,000 + 1,000 = 16,000 req/s
utilization           = 16,000 / 10,000 = 1.60
queue growth          = 16,000 - 10,000 = 6,000 req/s
other 4 nodes         = 1,000 / 10,000  = 10%
cluster average CPU   = (100% + 4 x 10%) / 5 = 28%
```

Above 1.0, arrivals exceed what the node serves, so the queue grows without bound and p99 climbs until requests time out. The 28% average looks healthy on a dashboard, so alert on per-node load.

1. Measure the hot rate. Read the key's req/s from per-key counters or sampling, and the node's capacity from a load test. The cluster average hides the problem.

2. Add a local cache on the app servers. With 20 app servers and a 1 s TTL, each server fetches the key at most once per second, so the node sees about 20 req/s. The cost is up to 1 s of staleness. If all 20 entries expire together, 20 fetches land at once, so jitter the TTLs.

3. Add replicas when staleness isn't allowed. Copies = ceil(H / (C x 0.65)) = ceil(15,000 / 6,500) = ceil(2.31) = 3. Each copy takes 5,000 req/s. The cost is 3 times the memory for that key and replication lag between copies.

4. Re-check per-node load. Success is every node under 65% and a flat p99.

| State | Hot-key load on the node | Node total | Utilization |
|---|---|---|---|
| Before | 15,000 req/s | 16,000 req/s | 1.60 |
| 20 local caches, 1 s TTL | 20 req/s | 1,020 req/s | 0.10 |
| 3 copies | 5,000 req/s | 6,000 req/s | 0.60 |

Local caches and copies work for a read key. A write key needs a split instead, because copies don't take writes. Local caches apply [caching](https://cogore.com/learn/caching), and the 3 copies are [read-replicas](https://cogore.com/learn/read-replicas).

The first Cogore level runs the same capacity-against-load arithmetic: [2,000 req/s reach a database that answers 1,000](https://cogore.com/play/signal-01). The [level map](https://cogore.com/map) shows the later chapters on caching and copies.

## How does detection start the system design hot key problem solution?

Hot key detection takes two signals: per-node load shows that a node is hot, and per-key counters or sampling show which key. Each tool has a cost and a blind spot, so use them in this order.

1. Alert on per-node load first. Divide the busiest node's req/s by the cluster median. If ordinary traffic is 1,000 req/s per node and one node serves 9,000 req/s, the ratio is 9, and a ratio far above 1 flags skew.

 Set the alert at the safe per-node rate from the copies formula (7,000 req/s if you chose 70% of C = 10,000 req/s), so it fires before saturation. Its blind spot: it names a node, not a key.

2. Set Redis to an LFU policy. Choose `allkeys-lfu` or `volatile-lfu` for `maxmemory-policy`. Under any other policy the scan doesn't have counters to read.

3. Run `redis-cli --hotkeys` against a replica, off-peak. The result is a snapshot, and a pass takes longer as the keyspace grows. It finds steady hot keys and can miss a burst that starts and ends between two runs.

4. Check a single suspect key with `OBJECT FREQ key`, which returns its access counter. The [Redis OBJECT FREQ docs](https://redis.io/docs/latest/commands/object-freq/) call the result a "logarithmic access frequency counter." Use it to rank keys against each other. Don't convert it to req/s to size copies.

5. Sample inside the application. Count 1 in every N = 100 requests by key in a small in-process map, and report the top 10 keys every 10 s.

 A key at 5,000 req/s yields about 50 samples/s, so multiply by 100 to estimate its rate. The cost is a little CPU and a capped map. A burst shorter than the report window can slip through.

Success looks like this: the node alert fires below C, and the top-key report names the key and its estimated req/s. That rate goes straight into the copies formula.

## How do you fix a read hot key?

You fix a read hot key by making more copies of the value or by removing duplicate fetches, because a read can be served from any copy. A celebrity profile is the usual case: system design notes on hot keys describe a celebrity or admin profile that "gets thousands of requests/sec" on a single key.

Assume that key takes 40,000 req/s and a node can safely serve 7,000 req/s (70% of a 10,000 req/s limit). Copies = ceil(40,000 / 7,000) = 6. Each fix leaves a different load on the owning node.

1. Local or near-cache copy. Each app server keeps the value in memory. With 50 servers and a 1 s TTL, the hot node sees about 50 req/s.

 Staleness lasts up to the TTL, and longer if an invalidation message is lost. Server-pushed invalidation beats hand-rolled invalidation, but it costs messages and tracking state. Memory is spent on every app server.

2. Read replicas spread reads across the owner plus 5 replicas, about 6,667 req/s each. Staleness equals replication lag, so a lagging replica returns an old value. Each copy costs the key's full memory, so 6 copies cost 6 times. The [caching and read-replicas concept pages](https://cogore.com/learn) show the effect on a board.

3. Key suffix fan-out. Store the value as `key#0` to `key#5` and read a random suffix. The suffixes land on different partitions, so each takes about 6,667 req/s. It costs 6 times the memory and 6 writes per update, and if one write fails, the suffixes briefly disagree.

4. Request coalescing. Concurrent misses for one key share a single backend fetch, so the hot node sees one fetch per key per process instead of one per request. It doesn't add staleness. Every waiting request shares the slowest fetch, and a failed fetch fails all of them.

Every TTL-based copy can stampede on expiry. When 6 suffixes expire together, 40,000 req/s of misses hit the origin at once. Add jitter to each TTL, for example 60 s plus or minus 10%, and pair it with coalescing.

## How do you fix a write hot key?

You fix a write hot key by splitting it into shards or by cutting the number of writes that reach it, because copies of a value that keeps changing would diverge. Replicas and local caches don't help here.

Assume a counter takes W = 12,000 increments/s and one node serves 10,000 req/s. The [Redis INCR command](https://redis.io/docs/latest/commands/incr/) "Increments the number stored at key by one", so a single key gives a correct count. All 12,000 writes/s still land on the owning node, which is 120% of its capacity.

1. Sharded counters. Write each increment to a random key from counter#0 to counter#3. With N = 4, each shard takes 12,000 / 4 = 3,000 writes/s. An exact total needs 4 reads, and a total read during writes can be stale or momentarily inconsistent.

2. Local aggregation. Each app server sums its increments and flushes every T seconds. With 20 servers and T = 1 s, the hot key takes 20 writes/s. Counts lag by up to 1 s, and a server that dies before its flush loses that sum.

3. Queue buffering. A queue smooths a burst, but a consumer still writes the key at the sustained 12,000/s unless it also batches. Pair it with batching in the consumer, or with suffixed keys when order doesn't matter.

4. Rate cap. A [token bucket](https://cogore.com/learn/token-bucket) limits a runaway or hostile writer and sheds the excess. It protects the node but doesn't change the design.

[DynamoDB's guide to write sharding](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/bp-partition-key-sharding.html) describes the same split for a [hot partition](https://cogore.com/blog/hot-partition) key. It says you "can add a random number to the partition key values to distribute the items among partitions".

Reads pay for it: "To read all the items for a given day, you would have to query the items for all the suffixes and then merge the results." If you shard a popular item's key into 10 suffixes, each suffix takes a tenth of the writes, and a full read costs 10 queries.

| Design | Writes/s on hot node | Read cost | Error or lag |
|---|---|---|---|
| Single INCR | 12,000 (120%) | 1 read | Exact |
| 4 shards | 3,000 per shard | 4 reads | Stale total during writes |
| 20 servers, T = 1 s | 20 | 1 read | Up to 1 s lag, loss on crash |
| Queue only | 12,000 sustained | 1 read | Delayed, same load |

Pick by exactness. If readers can accept a total that's 1 s old, local aggregation leaves the least load. If they need the total on every read, shards cost N reads each time.

## How do you stop a cache stampede on a hot key?

A [cache stampede](https://cogore.com/blog/cache-stampede-prevention) on a hot key happens when the entry expires or is evicted and every request that arrives before the refill goes to the database. The cache that fixed the read load now causes the outage.

Take a viral short link in a [URL shortener](https://cogore.com/c/url-shortener) at 20,000 req/s. Assume a database lookup takes 200 ms and the database answers 1,000 req/s.

```text
misses = 20,000 req/s x 0.2 s = 4,000 requests
drain  = 4,000 requests / 1,000 req/s = 4 s
```

All 4,000 requests ask for the same row. Queueing makes the lookup slower than 200 ms, so even more requests miss while it waits.

Each defense has a price:

- Request coalescing: one request refreshes the entry and the others wait for its result. The database sees 1 read instead of 4,000, and waiters pay the latency of one fetch. If that fetch fails, release the waiters with an error or a stale value.

- Jittered TTL: add a random offset to each copy's expiry so replicated or suffixed copies don't expire together. A single entry still expires once, so jitter doesn't protect it.
- Early refresh: refresh shortly before expiry so the entry never goes cold. It costs extra backend reads and needs a plan for a failed refresh, such as serving the old value for a bounded time and retrying.

Facebook's ["Scaling Memcache at Facebook" (NSDI 2013)](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf) documents a lease for this. In the paper's words, "a memcached instance gives a lease to a client to set data back into the cache when that client experiences a cache miss." The paper uses leases against two problems, stale sets and [thundering herds](https://cogore.com/blog/thundering-herd-problem), because only the client holding the token refills the key.

## Which system design hot key problem solution fits your access pattern?

The cheapest hot key fix is the one that brings the hot node under its safe rate with the staleness your product can tolerate. Here H is the hot key's req/s, S is the safe req/s for one node, and A, R, K, N and B are counts you choose.

| Option | Load left on the hot node | Staleness or exactness | Failure behavior |
| --- | --- | --- | --- |
| Read: local or client-side cache | A / TTL fetches/s | Stale up to TTL | Stampede if TTLs expire together; missed invalidation |
| Read: replicas | H / R per copy | Lags the primary | R times the memory; lagging copy serves old value |
| Read: suffix copies | H / K per copy | Stale if one copy misses an update | K times the memory; each write touches K keys |
| Read: request coalescing | 1 fetch per node per refill | Exact at fetch time | One slow fetch stalls every waiter |
| Write: sharded counters | H / N per shard | Exact only by reading all N | Exact read costs N reads; skipped shard gives a stale total |
| Write: batching | H / B writes/s | Delayed by flush interval | Crash loses the unflushed batch |
| Write: queue buffering | Drain rate, set at or below S | Delayed by backlog | Backlog grows if H stays above drain rate |
| Both: approximate count plus cached reads | H / N writes/s, 1 read per TTL | Count lags by up to TTL | Shows an old total; a lost shard undercounts |

Every system design hot key problem solution starts by naming the pattern. Reads can be served from any copy, so copies and coalescing fit them. Writes change the value, so copies would diverge, and only splitting or cutting the write stream helps.

Then size the fix. Copies, shards or batch size come from ceil(H / S), and the cheapest row that reaches that number wins.

A local cache doesn't need new hardware, but it gives up freshness. Replicas and suffix copies cost memory and keep the value fresher. Exact counters cost N reads on every read, so a product that can show a count a few seconds old should take the delayed total.

For a read-heavy key, such as a celebrity profile or viral link where a slightly old value is fine, start with a local cache plus coalescing. Add replicas only if A / TTL still exceeds S, and pair any cached entry with a jittered TTL or an early refresh.

For a write-heavy key, such as a like or view counter, shard it when you need exact totals. Batch or buffer it when a delayed total is fine.

For a key that's both, such as a viral post with likes shown live, shard the writes and serve the total from a cache with a short TTL.

In an interview, name the key and its pattern, for example "the viral post's like count, which is write heavy." State that one key sits on one node, size the fix as ceil(H / S), name its cost, and say you'd detect the key with per-node load alerts and per-key counters.

## Frequently asked questions

### How do you solve the hot key problem in system design?

Match the fix to the access pattern. For read hot keys, copy the value with local caches, replicas or suffixed copies, and coalesce requests on expiry. For write hot keys, use sharded counters, batching or a queue buffer, after detecting the key and sizing copies from its req/s.

### Does consistent hashing fix a hot key?

Consistent hashing spreads different keys across nodes, but each single key still maps to one node. Ten nodes still send all of a hot key's traffic to one of them. Only copies or shards, each with its own name, spread that load.

### How do I find hot keys in Redis?

Run [redis-cli with --hotkeys](https://redis.io/docs/latest/develop/tools/cli/), which only works under an LFU maxmemory policy, then read a suspect key's counter with OBJECT FREQ. The scan walks the keyspace, so run it against a replica or off peak.

### What is the difference between a hot key and a hot partition?

A hot key is one key with too much traffic. A hot partition is a partition overloaded by any mix of keys. In DynamoDB, [adaptive capacity](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/burst-adaptive-capacity.html) helps within its documented limits, but one very hot item still needs key design.

### How do I answer the hot key follow-up in an interview?

Say whether the key is read or written, then show the arithmetic: 50,000 req/s against a 10,000 req/s node needs at least 5 copies, plus headroom. Name the cost, such as stale reads or N reads per exact count.

## What are the next steps for a system design hot key problem solution?

The next steps run from cheapest to most effort: measure, size, then protect cached entries.

- Today, turn on per-key frequency tracking and compare the busiest node's load with the median node's. A wide gap points to one key.

- This week, label each hot key read heavy or write heavy. Then compute copies or shards as ceil(H / S), where H is the key's req/s and S is the safe per-node rate: capacity C times the utilization you allow.
- Before the next launch, add jittered TTL and request coalescing to every hot cache entry, so one expiry doesn't send every request to the database.

To practice the capacity arithmetic, [play level 1 on Cogore](https://cogore.com/play/signal-01). It runs a deterministic simulation: you watch capacity saturate, fix it, and the same board gives the same result every run. It doesn't touch your own systems. To pick a different starting point, open the [level map](https://cogore.com/map).

## Sources

[Redis Cluster specification](https://redis.io/docs/latest/operate/oss_and_stack/reference/cluster-spec/) · [Best practices for designing and using partition keys…](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/bp-partition-key-design.html) · [Play level 1: Overloaded database](https://cogore.com/play/signal-01) · [OBJECT FREQ | Redis Docs](https://redis.io/docs/latest/commands/object-freq/) · [INCR | Redis Docs](https://redis.io/docs/latest/commands/incr/) · [Using write sharding to distribute workloads evenly in your…](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/bp-partition-key-sharding.html) · [Scaling Memcache at Facebook (NSDI 2013)](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf) · [Redis CLI | Redis Docs](https://redis.io/docs/latest/develop/tools/cli/). Every other source is linked where the article cites it.

Facts checked on 30 October 2026 against 9 sources.
