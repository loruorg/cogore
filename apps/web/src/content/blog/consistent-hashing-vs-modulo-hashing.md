---
description: "Consistent hashing vs modulo hashing: which moves fewer keys? Adding node 4 moves 75% of keys with modulo and about 25% with a ring. Compare the database load."
faq:
  - answer: "Amazon DynamoDB's documented behavior does not include a consistent hashing ring. The managed service documented today partitions data by size and throughput. The 2007 Dynamo paper describes partitioning on a ring with virtual nodes, so the ring design belongs to the paper."
    question: Does DynamoDB use consistent hashing?
  - answer: "The number depends on how a system places points, so no single count fits. Cassandra 4.0's documentation lists num_tokens: 16. A test of 100,000 keys compared 1, 10 and 150 virtual nodes per server, and one virtual node per server balanced far worse than modulo."
    question: How many virtual nodes do I need per server?
  - answer: "Envoy, HAProxy and NGINX all document a consistent hashing option. Envoy's ring/modulo hash balancer implements consistent hashing. HAProxy's hash-type consistent setting looks keys up in a tree of server entries. NGINX's hash directive uses the ketama method when you add the consistent parameter."
    question: Do Envoy, HAProxy and NGINX offer consistent hashing?
publishDate: "2026-12-23"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/consistent-hashing-vs-modulo-hashing#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1757218\",\"@type\":\"Thing\",\"description\":\"hashing technique\",\"name\":\"Consistent hashing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Consistent_hashing\",\"https://www.wikidata.org/wiki/Q1757218\",\"https://www.google.com/search?kgmid=/m/07crkq\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1799665\",\"@type\":\"Thing\",\"description\":\"computational operation\",\"name\":\"Modulo\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Modulo\",\"https://www.wikidata.org/wiki/Q1799665\",\"https://www.google.com/search?kgmid=/m/04w0vr\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-23\",\"description\":\"Consistent hashing vs modulo hashing: which moves fewer keys? Adding node 4 moves 75% of keys with modulo and about 25% with a ring. Compare the database load.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Amazon DynamoDB's documented behavior does not include a consistent hashing ring. The managed service documented today partitions data by size and throughput. The 2007 Dynamo paper describes partitioning on a ring with virtual nodes, so the ring design belongs to the paper.\"},\"name\":\"Does DynamoDB use consistent hashing?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"The number depends on how a system places points, so no single count fits. Cassandra 4.0's documentation lists num_tokens: 16. A test of 100,000 keys compared 1, 10 and 150 virtual nodes per server, and one virtual node per server balanced far worse than modulo.\"},\"name\":\"How many virtual nodes do I need per server?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Envoy, HAProxy and NGINX all document a consistent hashing option. Envoy's ring/modulo hash balancer implements consistent hashing. HAProxy's hash-type consistent setting looks keys up in a tree of server entries. NGINX's hash directive uses the ketama method when you add the consistent parameter.\"},\"name\":\"Do Envoy, HAProxy and NGINX offer consistent hashing?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q183427\",\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\",\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q616639\",\"@type\":\"Thing\",\"description\":\"Free and open-source, distributed, wide column store, NoSQL database management system.\",\"name\":\"Apache Cassandra\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Cassandra\",\"https://www.wikidata.org/wiki/Q616639\",\"https://www.google.com/search?kgmid=/m/04f32m3\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q15731832\",\"@type\":\"Thing\",\"description\":\"cloud database provided as a service\",\"name\":\"Amazon DynamoDB\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_DynamoDB\",\"https://www.wikidata.org/wiki/Q15731832\",\"https://www.google.com/search?kgmid=/m/0h_bxxk\"]}],\"name\":\"Consistent hashing vs modulo hashing for caches\",\"url\":\"https://cogore.com/blog/consistent-hashing-vs-modulo-hashing\"},{\"@id\":\"https://cogore.com/blog/consistent-hashing-vs-modulo-hashing#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1757218\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1799665\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Redis Cluster specification\",\"url\":\"https://redis.io/docs/latest/operate/oss_and_stack/reference/cluster-spec/\"},{\"@type\":\"CreativeWork\",\"name\":\"A Fast, Minimal Memory, Consistent Hash Algorithm\",\"url\":\"https://arxiv.org/abs/1406.2294\"},{\"@type\":\"CreativeWork\",\"name\":\"Consistent Hashing with Bounded Loads\",\"url\":\"https://research.google/blog/consistent-hashing-with-bounded-loads/\"},{\"@type\":\"CreativeWork\",\"name\":\"Dynamo: Amazon's Highly Available Key-value Store (SOSP 2007)\",\"url\":\"https://www.allthingsdistributed.com/files/amazon-dynamo-sosp2007.pdf\"},{\"@type\":\"CreativeWork\",\"name\":\"Partitions and data distribution - Amazon DynamoDB Developer Guide\",\"url\":\"https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/HowItWorks.Partitions.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Supported load balancers - Envoy documentation\",\"url\":\"https://www.envoyproxy.io/docs/envoy/latest/intro/arch_overview/upstream/load_balancing/load_balancers\"},{\"@type\":\"CreativeWork\",\"name\":\"HAProxy configuration manual\",\"url\":\"https://docs.haproxy.org/3.0/configuration.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Module ngx_http_upstream_module - nginx documentation\",\"url\":\"https://nginx.org/en/docs/http/ngx_http_upstream_module.html\"},{\"@type\":\"CreativeWork\",\"name\":\"About Cogore\",\"url\":\"https://cogore.com/about\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-23\",\"description\":\"Consistent hashing vs modulo hashing: which moves fewer keys? Adding node 4 moves 75% of keys with modulo and about 25% with a ring. Compare the database load.\",\"headline\":\"Consistent hashing vs modulo hashing for caches\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/consistent-hashing-vs-modulo-hashing#webpage\"},\"keywords\":[\"consistent hashing vs modulo hashing\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/consistent-hashing-vs-modulo-hashing#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q183427\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\"},{\"@id\":\"https://www.wikidata.org/wiki/Q616639\"},{\"@id\":\"https://www.wikidata.org/wiki/Q15731832\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1625},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - consistent hashing
  - modulo hashing
  - caching
  - distributed systems
  - redis cluster
  - load balancing
title: Consistent hashing vs modulo hashing for caches
updatedDate: "2026-12-27"
---

**In consistent hashing vs modulo hashing, modulo spreads keys evenly and costs O(1), but going from 3 to 4 nodes moves 75% of keys, since only 3 of every 12 hash values keep the same remainder. A ring moves about 1/N (25% here), yet needs virtual nodes to balance and a sorted lookup. Use modulo for a fixed node count, a ring when nodes change.**

Adding a cache node to a live tier drops the hit rate and floods the database. In one test of consistent hashing vs modulo hashing, 100,000 keys ran through Redis cache nodes in front of Postgres. When a 4th node joined, [modulo hashing](https://cogore.com/blog/modulo-hashing) pushed the hit rate down to 25% and sent 62,742 extra queries to Postgres in the next 60 seconds.

You can compute the share of keys that move, size the database load in req/s, then pick a scheme.

> **Key Takeaways**
> - A database sized for 1,000 req/s (5% misses at 20,000 req/s) sees 5,200 req/s when a ring's hit rate falls to 74%.
> - A ring balances key count, not per-key traffic. Local caching, replicas or key salting spread a hot key.
> - [Redis Cluster maps keys](https://redis.io/docs/latest/operate/oss_and_stack/reference/cluster-spec/) to 16384 slots, so you move only the slots you choose.

## Consistent hashing vs modulo hashing: how do they compare?

In consistent hashing vs modulo hashing, modulo wins on balance and lookup cost, and a ring wins on how few keys move when nodes change.

| Property | Modulo hashing | Consistent hash ring |
| --- | --- | --- |
| Keys moved on join | N/(N+1) | About 1/(N+1) |
| Keys moved on loss | (N-1)/N | About 1/N |
| Balance | Even with a good hash | Uneven at 1 point per node, even with virtual nodes |
| Lookup cost | O(1) | O(log P) |
| Extra structure | None | Sorted list of P points |

A loss mirrors a join. Going from 4 nodes to 3, modulo moves 3 of 4 keys, and the ring moves only the lost node's 1/4.

Modulo spreads keys evenly until N changes. A ring with one point per node cuts the hash space into arcs of unequal length. In one 100,000-key test, a ring with 1 virtual node balanced load far worse than mod N.

Virtual nodes fix that by giving each node many points. The cost is memory for P points and a binary search over a sorted list.

In the same test, 150 virtual nodes held the hit rate at 74% after a 4th node joined and sent 21,730 extra queries to Postgres, against 62,742 for modulo.

## Why does modulo hashing remap most keys when a node joins?

Modulo hashing remaps most keys when a node joins because a key keeps its node only if its hash h gives the same remainder under N nodes and under N+1 nodes.

Take 3 nodes growing to 4. The remainders repeat every 12 hash values (3 × 4), so residues 0 to 11 cover every case.

```text
h mod 12:  0 1 2 3 4 5 6 7 8 9 10 11
h mod 3:   0 1 2 0 1 2 0 1 2 0 1 2
h mod 4:   0 1 2 3 0 1 2 3 0 1 2 3
```

Only residues 0, 1 and 2 match, so 3 of 12 keys stay (25%) and 9 move (75%). Going from 4 to 3 nodes compares the same two remainders, so the same 3 residues match and 75% move on a loss too.

For any N, h mod N(N+1) fixes both remainders, and only N of those N(N+1) residues agree. So 1/(N+1) of keys stay, and the moved share grows with N:

```text
3 to 4:     25% stay, 75% move
9 to 10:    10% stay, 90% move
99 to 100:   1% stay, 99% move
```

On a consistent hash ring, a new node takes over only the arcs its points claim, so a join remaps about K/N keys on average (K is the key count), roughly 1/(N+1) of them.

## Consistent hashing vs modulo hashing: what reaches the database when a node joins or dies?

A cache node joining or dying sends traffic to the database because every key that changes owner misses until its new node refills it.

Assume 2,000 req/s of reads, a database that answers 1,000 req/s, a 95% hit rate and keys spread evenly. Assume also that moved keys all miss until refilled. In steady state, 2,000 × 5% = 100 req/s reach the database, a tenth of what it can answer.

```text
Modulo, 3 to 4 nodes: 25% of keys keep their node
  hit rate = 95% x 25% = 23.75%
  database = 2,000 x 76.25% = about 1,525 req/s

Ring, 3 to 4 nodes: 75% of keys keep their node
  hit rate = 95% x 75% = 71.25%
  database = 2,000 x 28.75% = about 575 req/s
```

Under modulo, 1,525 req/s reach a database that answers 1,000. It saturates, queues build, and p99 and error rate fail. The ring sends 575 req/s, and that's under the limit.

The ring can still overload a database sized only for the steady 100 req/s plus a thin margin. Size the database for the move, and warm a new node before it takes traffic.

You can rebuild this load in the [sandbox](https://cogore.com/sandbox) and watch the database part saturate, or [open the level map](https://cogore.com/map) to find the caching levels.

## What does a hash ring not fix?

A hash ring leaves two problems in place: hot keys and stale copies.

Suppose one celebrity profile draws 5,000 req/s. Every one of those requests goes to the single node that owns that key, and adding nodes doesn't split it. In a test of 100,000 keys, no setting helped a hot key.

Stale copies appear after ownership changes, because a cache node doesn't delete a key when requests for it stop arriving. Follow one key, k:

1. Node A owns k and holds its value.
2. Node B joins and takes over k. A client writes a new value of k on B.
3. B leaves, and ownership of k returns to A.
4. A still holds the old k and serves it.

Two fixes close the gap: set a TTL on every entry, or delete k on the old owner when ownership moves.

## Which scheme fits your cache: slots, a ring or something else?

Pick plain modulo when the node count is fixed or changes on a schedule, and move to a slot table, a ring or another scheme when nodes join and fail while the cache shields a database near its limit.

1. Fixed N, a cache you can rebuild offline, or a planned resize: use modulo. It's even and O(1), and you pay the remap once, at a time you choose.
2. Frequent joins and losses, with a cache in front of a database near capacity: avoid modulo. With 2,000 req/s of reads and a database that answers 1,000 req/s, a 3-to-4 modulo change moves 75% of keys, so up to 1,500 req/s can miss.
3. Slot table: hash to a fixed, large slot count, then look up the owner in a slot-to-node table. If you use 1,024 slots, going from 4 to 5 nodes moves about 205 slots (1,024 / 5), or 20% of keys. The price is a table to store and a rule for picking which slots move.
4. Ring: moves about 1/N of keys. It needs a sorted structure, a binary search per lookup and virtual nodes for balance.
5. Rendezvous hashing: no ring and no table, because each lookup scores all N nodes and takes the highest. It gives up O(1) lookup, since the cost grows with N.
6. Jump consistent hash: [Lamping and Veach describe it](https://arxiv.org/abs/1406.2294) as "a fast, minimal memory, consistent hash algorithm".
7. Bounded loads: Google Research published [Consistent Hashing with Bounded Loads](https://research.google/blog/consistent-hashing-with-bounded-loads/) to cap how much load one node takes. It accepts some extra key movement in exchange for that cap.

Redis Cluster uses a slot table. The slot is the CRC16 of the key modulo 16384, and slots move between nodes.

## Frequently asked questions

### Does DynamoDB use consistent hashing?

The 2007 [Dynamo paper](https://www.allthingsdistributed.com/files/amazon-dynamo-sosp2007.pdf) describes partitioning on a ring with virtual nodes. The managed Amazon DynamoDB service [documented today](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/HowItWorks.Partitions.html) partitions data by size and throughput, so the ring belongs to the 2007 design.

### How many virtual nodes do I need per server?

The count depends on how a system places points, so there's no single number that fits. [Cassandra 4.0's documentation](https://cassandra.apache.org/doc/4.0/cassandra/configuration/cass_yaml_file.html) lists num_tokens: 16, and a test of 100,000 keys compared 1, 10 and 150 virtual nodes per server, where 1 balanced far worse than modulo.

### Do Envoy, HAProxy and NGINX offer consistent hashing?

All three document an option. [Envoy's ring/modulo hash balancer](https://www.envoyproxy.io/docs/envoy/latest/intro/arch_overview/upstream/load_balancing/load_balancers) implements consistent hashing.

[HAProxy's hash-type consistent](https://docs.haproxy.org/3.0/configuration.html) looks keys up in a tree of server entries, and [NGINX's hash directive](https://nginx.org/en/docs/http/ngx_http_upstream_module.html) uses the ketama method when you add the consistent parameter.

## Test consistent hashing vs modulo hashing on a board

To test consistent hashing vs modulo hashing yourself, rebuild the case on a board: 2,000 req/s of reads, a cache tier and a database that answers 1,000 req/s. Add a node, watch the hit rate fall and the database saturate, then fix it with a slot table.

Each run of the same design gives the same result, because [the simulation is deterministic](https://cogore.com/about).

Start with [level 1 on the board](https://cogore.com/play/signal-01), read the concept pages on [partitioning and caching](https://cogore.com/learn), or see both schemes run on one case in [modulo hash vs consistent hash](https://cogore.com/vs/modulo-hash-vs-consistent-hash).

## Sources

[Redis Cluster specification](https://redis.io/docs/latest/operate/oss_and_stack/reference/cluster-spec/) · [A Fast, Minimal Memory, Consistent Hash Algorithm](https://arxiv.org/abs/1406.2294) · [Consistent Hashing with Bounded Loads](https://research.google/blog/consistent-hashing-with-bounded-loads/) · [Dynamo: Amazon's Highly Available Key-value Store (SOSP…](https://www.allthingsdistributed.com/files/amazon-dynamo-sosp2007.pdf) · [Partitions and data distribution - Amazon DynamoDB…](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/HowItWorks.Partitions.html) · [Supported load balancers - Envoy documentation](https://www.envoyproxy.io/docs/envoy/latest/intro/arch_overview/upstream/load_balancing/load_balancers) · [HAProxy configuration manual](https://docs.haproxy.org/3.0/configuration.html) · [Module ngx_http_upstream_module - nginx documentation](https://nginx.org/en/docs/http/ngx_http_upstream_module.html). Every other source is linked where the article cites it.

Facts checked on 20 December 2026 against 9 sources.
