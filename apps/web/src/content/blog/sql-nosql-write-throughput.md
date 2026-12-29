---
description: SQL vs NoSQL for high write throughput? The storage engine and its settings decide it. Learn when one tuned node, partitioning, an LSM store or a queue wins.
faq:
  - answer: NoSQL does not always write faster than SQL. Write speed depends mainly on the storage engine, durability settings and indexes, not the label. A tuned PostgreSQL node, partitioned SQL, or a queue in front can meet a target that a poorly keyed NoSQL table misses. Pick the cheaper design that passes your write target.
    question: Does NoSQL always write faster than SQL?
  - answer: "PostgreSQL partitioning does not scale writes across servers. PostgreSQL's docs describe partitioning as splitting one logical table into smaller physical pieces. On one server those pieces share the same CPU and disk, so write capacity grows only when a sharding layer places partitions on separate nodes."
    question: Does PostgreSQL partitioning scale writes across servers?
  - answer: "You can mix SQL and NoSQL in one system by putting a queue between them that feeds each store. The cost is keeping the two stores in step: lag, duplicate deliveries that need idempotent consumers, and a repair path when they disagree."
    question: Can I mix SQL and NoSQL in one system?
image: /blog/sql-nosql-write-throughput/featured-85fe1083123e.webp
image_alt: Illustration for How to pick SQL vs NoSQL for high write throughput
publishDate: "2026-12-18"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/sql-nosql-write-throughput#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q82231\",\"@type\":\"Thing\",\"description\":\"class of database systems for storage and retrieval of modeled data other than relational databases\",\"name\":\"NoSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/NoSQL\",\"https://www.wikidata.org/wiki/Q82231\",\"https://www.google.com/search?kgmid=/m/076tfwq\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q47607\",\"@type\":\"Thing\",\"description\":\"relational database language that allows to extract from data tables a series of records with selection, sorting and computation criteria, or to update, delete or add records\",\"name\":\"SQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/SQL\",\"https://www.wikidata.org/wiki/Q47607\",\"https://www.google.com/search?kgmid=/m/075st\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\",\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]}],\"datePublished\":\"2026-12-18\",\"description\":\"SQL vs NoSQL for high write throughput? The storage engine and its settings decide it. Learn when one tuned node, partitioning, an LSM store or a queue wins.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"NoSQL does not always write faster than SQL. Write speed depends mainly on the storage engine, durability settings and indexes, not the label. A tuned PostgreSQL node, partitioned SQL, or a queue in front can meet a target that a poorly keyed NoSQL table misses. Pick the cheaper design that passes your write target.\"},\"name\":\"Does NoSQL always write faster than SQL?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"PostgreSQL partitioning does not scale writes across servers. PostgreSQL's docs describe partitioning as splitting one logical table into smaller physical pieces. On one server those pieces share the same CPU and disk, so write capacity grows only when a sharding layer places partitions on separate nodes.\"},\"name\":\"Does PostgreSQL partitioning scale writes across servers?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"You can mix SQL and NoSQL in one system by putting a queue between them that feeds each store. The cost is keeping the two stores in step: lag, duplicate deliveries that need idempotent consumers, and a repair path when they disagree.\"},\"name\":\"Can I mix SQL and NoSQL in one system?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1165204\",\"@type\":\"Thing\",\"description\":\"cross-platform document-oriented database management system\",\"name\":\"MongoDB\",\"sameAs\":[\"https://en.wikipedia.org/wiki/MongoDB\",\"https://www.wikidata.org/wiki/Q1165204\",\"https://www.google.com/search?kgmid=/m/05z_r2n\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q15731832\",\"@type\":\"Thing\",\"description\":\"cloud database provided as a service\",\"name\":\"Amazon DynamoDB\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_DynamoDB\",\"https://www.wikidata.org/wiki/Q15731832\",\"https://www.google.com/search?kgmid=/m/0h_bxxk\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q616639\",\"@type\":\"Thing\",\"description\":\"Free and open-source, distributed, wide column store, NoSQL database management system.\",\"name\":\"Apache Cassandra\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Cassandra\",\"https://www.wikidata.org/wiki/Q616639\",\"https://www.google.com/search?kgmid=/m/04f32m3\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q848010\",\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q756100\",\"@type\":\"Thing\",\"description\":\"JavaScript runtime environment\",\"name\":\"Node.js\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Node.js\",\"https://www.wikidata.org/wiki/Q756100\",\"https://www.google.com/search?kgmid=/m/0bbxf89\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q580427\",\"@type\":\"Thing\",\"description\":\"data structure for database query optimization at the expense of write and storage to maintain the index structure\",\"name\":\"Database index\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_index\",\"https://www.wikidata.org/wiki/Q580427\",\"https://www.google.com/search?kgmid=/m/05q990\"]}],\"name\":\"How to pick SQL vs NoSQL for high write throughput\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/nvzOuDdoXNy3RB2Eva18bv34OMDydDIh.webp\"},\"url\":\"https://cogore.com/blog/sql-nosql-write-throughput\"},{\"@id\":\"https://cogore.com/blog/sql-nosql-write-throughput#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q82231\"},{\"@id\":\"https://www.wikidata.org/wiki/Q47607\"},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Transactions - MongoDB Manual\",\"url\":\"https://www.mongodb.com/docs/manual/core/transactions/\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Write-Ahead Logging (WAL)\",\"url\":\"https://www.postgresql.org/docs/current/wal-intro.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Write Ahead Log (WAL) · facebook/rocksdb Wiki\",\"url\":\"https://github.com/facebook/rocksdb/wiki/Write-Ahead-Log-(WAL)\"},{\"@type\":\"CreativeWork\",\"name\":\"Storage Engine | Apache Cassandra Documentation\",\"url\":\"https://cassandra.apache.org/doc/latest/cassandra/architecture/storage-engine.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Apache Cassandra Documentation: Dynamo\",\"url\":\"https://cassandra.apache.org/doc/latest/cassandra/architecture/dynamo.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Write Ahead Log settings\",\"url\":\"https://www.postgresql.org/docs/current/runtime-config-wal.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Asynchronous Commit\",\"url\":\"https://www.postgresql.org/docs/current/wal-async-commit.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Best practices for designing and using partition keys effectively - Amazon DynamoDB\",\"url\":\"https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/bp-partition-key-design.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Query - Amazon DynamoDB API Reference\",\"url\":\"https://docs.aws.amazon.com/amazondynamodb/latest/APIReference/API_Query.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Table Partitioning - PostgreSQL Documentation\",\"url\":\"https://www.postgresql.org/docs/current/ddl-partitioning.html\"}],\"dateModified\":\"2026-12-18\",\"datePublished\":\"2026-12-18\",\"description\":\"SQL vs NoSQL for high write throughput? The storage engine and its settings decide it. Learn when one tuned node, partitioning, an LSM store or a queue wins.\",\"headline\":\"How to pick SQL vs NoSQL for high write throughput\",\"image\":\"https://api.birchseek.com/m/nvzOuDdoXNy3RB2Eva18bv34OMDydDIh.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/sql-nosql-write-throughput#webpage\"},\"keywords\":[\"sql vs nosql for high write throughput\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/sql-nosql-write-throughput#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1165204\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"},{\"@id\":\"https://www.wikidata.org/wiki/Q15731832\"},{\"@id\":\"https://www.wikidata.org/wiki/Q616639\"},{\"@id\":\"https://www.wikidata.org/wiki/Q848010\"},{\"@id\":\"https://www.wikidata.org/wiki/Q756100\"},{\"@id\":\"https://www.wikidata.org/wiki/Q580427\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1748},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"rate-seeking algorithm\",\"name\":\"Exponential backoff\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Exponential_backoff\",\"https://www.wikidata.org/wiki/Q1417920\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"key element of a service-level agreement\",\"name\":\"Service-level objective\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Service-level_objective\",\"https://www.wikidata.org/wiki/Q3480069\",\"https://www.google.com/search?kgmid=/m/041jvf\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - sql
  - nosql
  - write throughput
  - lsm tree
  - sharding
  - message queue
title: How to pick SQL vs NoSQL for high write throughput
---

**For sql vs nosql for high write throughput, the storage engine and its settings set the limit, not the SQL or NoSQL label: indexes per write, batching, commit durability, partitioning and replica acknowledgement decide the rate. A tuned relational node, partitioned SQL, an LSM store or a queue ahead of a database can each pass a write target, so choose the cheapest one that passes. Pick log-structured storage when sustained writes outgrow one tuned node.**

02:47. The pager is loud. Assume a write burst sends 2,000 req/s to the primary and the database can answer 1,000. The other 1,000 req/s queue, and p99 climbs with every second.

This is the problem for any engineer or student choosing a store for a write-heavy workload, at work or in an interview. With short arithmetic you can estimate capacity, name the part that saturates and pick a design by its targets.

> **Key Takeaways**
> - Against a node that accepts 1,000 writes/s, a 2,000 writes/s load needs at least 2 nodes at full use, and more for headroom.
> - A queue helps only while the average write rate stays below what the database drains.
> - One hot partition key caps a table, however many nodes it has.
> - [MongoDB multi-document transactions](https://www.mongodb.com/docs/manual/core/transactions/) and Cassandra lightweight transactions exist, each with limits, so "NoSQL has no transactions" is unsafe.

## SQL vs NoSQL for high write throughput: which design passes?

Four designs can pass a high write target, and each one runs out of room at a different part.

![Illustration for SQL vs NoSQL for high write throughput: which design passes?](/blog/sql-nosql-write-throughput/image-1-209be8cc98e1.webp)

| Criterion | Tuned single node | Partitioned SQL | LSM-based NoSQL | Queue plus database |
| --- | --- | --- | --- | --- |
| What limits writes | Disk and commit work on one node | A hot partition | Compaction I/O headroom | Average drain rate of the database |
| What you give up | Room to grow past one node | Cross-partition transactions | Ad-hoc queries, joins | Instant confirmation |
| Relative cost | Lowest | Rises with each node | Rises with each node | Queue part plus database |

To get USD/mo, price each design with the figures on the [Cogore numbers page](https://cogore.com/numbers). Those prices are Cogore's own and don't match any one cloud provider.

The shape of the workload picks the design:

- The write rate fits one node after tuning, and you need transactions or ad-hoc queries: stay on one node.
- The write rate exceeds one node, and every write carries a key that spreads evenly: partition. A skewed key sends the load to one partition.
- Bursts exceed what the database drains, but the average doesn't: add a queue. If the average is higher, the queue only grows.
- Writes are sustained, reads are lookups by key, and you can live without joins: a log-structured store earns its trade-offs.

## SQL vs NoSQL for high write throughput: which engine writes faster?

Neither is faster by label: a log-structured (LSM) engine makes each write cheaper up front than a page-oriented B-tree engine, then pays the cost later in compaction.

A B-tree engine updates data pages in place, so each write can mean random disk I/O plus an update to every index. An LSM engine appends the write to a log and an in-memory memtable, then merges sorted files later in compaction. The cost moves from the write itself to compaction, extra writes and reads.

PostgreSQL is page-oriented, and its [write-ahead logging documentation](https://www.postgresql.org/docs/current/wal-intro.html) says "changes to data files (where tables and indexes reside) must be written only after those changes have been logged". In PostgreSQL, one row insert adds a log record, then changes a table page and each index page.

Cassandra and RocksDB are log-structured. [Cassandra's storage engine documentation](https://cassandra.apache.org/doc/latest/cassandra/architecture/storage-engine.html) lists the write path as logging to the commit log, writing to the memtable, flushing the memtable, and storing data in SSTables. Compaction merges those SSTables later. [RocksDB's WAL wiki](https://github.com/facebook/rocksdb/wiki/Write-Ahead-Log-(WAL)) shows the same pattern: RocksDB also writes each update to a memtable and a write-ahead log.

The LSM side carries three costs:

- Extra writes: compaction rewrites the same data each time it merges files.
- Slower reads: a read may check several files.
- Disk contention: compaction competes with live writes for the disk.

## Which settings move write speed more than the database label?

Indexes per write, batching, commit durability and replica acknowledgement move write speed more than the SQL or NoSQL label, and each one trades speed for something else.

Indexes come first. Every secondary index is another structure the engine updates on each insert, so each index adds work per write. Dropping indexes speeds up inserts, but it'll slow any query that filtered on them. Write-optimized NoSQL stores get their speed by answering mostly key lookups, which costs you ad-hoc queries and joins.

Batching lets many rows share one commit, so there are fewer commits per row. The failure unit grows with it. If a batch holds 500 rows, one bad row can fail or retry all 500. Batches that span partitions also lose single-node transaction guarantees.

Commit durability decides when the client hears success. [PostgreSQL's `synchronous_commit` setting](https://www.postgresql.org/docs/current/runtime-config-wal.html) "specifies how much WAL processing must complete before the database server returns a success indication to the client." Relaxing it means, in the words of [PostgreSQL's asynchronous commit page](https://www.postgresql.org/docs/current/wal-async-commit.html), "the most recent transactions may be lost if the database should crash."

Replica acknowledgement decides how many copies must confirm. [Cassandra's Dynamo documentation](https://cassandra.apache.org/doc/latest/cassandra/architecture/dynamo.html) describes the levels: in Cassandra, ONE waits for a single replica, QUORUM for a majority, and ALL for every replica. ONE is fastest, and a read may miss the write. ALL stalls when one replica is down.

Waiting for more replicas adds latency, and waiting for fewer risks loss on failover. Durability, consistency and speed are three separate axes: commit settings move durability, and replica acknowledgement mainly moves consistency.

## How many nodes does a 2,000 writes/s burst need?

A 2,000 writes/s burst needs at least 2 nodes when each node accepts 1,000 writes/s, and a real plan needs more than 2. Assume those two rates, plus the queue figures in the block:

```text
Arrival:   2,000 writes/s
One node:  accepts 1,000 writes/s
Nodes = 2,000 / 1,000 = 2 nodes at 100% utilization, no headroom

Queue option (assumed): 60 s burst at 2,000/s, drained at 1,000/s,
steady rate 500/s
Backlog     = (2,000 - 1,000) x 60 s = 60,000 queued writes
Spare drain = 1,000 - 500 = 500/s
Drain time  = 60,000 / 500 = 120 s
```

Two nodes at 100% don't have room for a spike or a lost node. A real plan leaves headroom for bursts and failures, so the count rises above 2.

A queue in front of the database changes the answer. The database is the part that saturates: 2,000 writes/s reach it and it answers 1,000. One node can ride out the 60 s burst if the backlog drains afterward, which here takes 120 s.

The queue fails when the steady rate is at or above the drain rate. At a steady 1,000/s the spare drain is 0, so the backlog won't shrink.

The queue also adds delay, so confirm a write only after it is stored. Acking from the queue first carries the same risk as a [write-back cache](https://cogore.com/blog/write-back-write-through-cache), which acks before the store has the write and can lose it. Make retries safe with an [idempotency key](https://cogore.com/blog/idempotency-key-example).

Price each option in USD/mo from the published [numbers](https://cogore.com/numbers). You can test both designs on a board in [level 1](https://cogore.com/play/signal-01). Cogore's simulation is deterministic, so the same design gives the same result, and its [concept pages](https://cogore.com/learn) explain each part before you build.

## What do sharding and write-optimized stores take away?

Sharding and write-optimized stores take away ad-hoc queries, cheap cross-partition transactions and freedom in choosing a partition key.

The partition key sets the ceiling. It also caps a single partition at 1,000 write capacity units.

If you key an events table on today's date, every write that day shares one key and lands on one partition. That one partition's limit applies however much capacity the table has. A sharded SQL table keyed by a celebrity account id fails the same way: one shard takes that account's writes while the others idle. Keep each transaction inside one shard key where you can, because a transaction that spans shards isn't cheap.

Write-optimized NoSQL also limits how you read. [DynamoDB's Query call](https://docs.aws.amazon.com/amazondynamodb/latest/APIReference/API_Query.html) requires "the name of the partition key attribute and a single value for that attribute," so a question without a key is not a query.

Some old claims about NoSQL no longer hold. MongoDB "supports multi-document transactions," though the [MongoDB transactions manual](https://www.mongodb.com/docs/manual/core/transactions/) adds that "a multi-document transaction incurs a greater performance cost over single document writes."

SQL can spread writes too. [PostgreSQL declarative partitioning](https://www.postgresql.org/docs/current/ddl-partitioning.html) splits "what is logically one large table into smaller physical pieces," and a sharding layer such as Citus or Vitess spreads those pieces across nodes.

## Frequently asked questions

### Does NoSQL always write faster than SQL?

No. Write speed depends mainly on the storage engine, durability settings and indexes. A tuned PostgreSQL node, partitioned SQL, or a queue in front can meet a target that a poorly keyed NoSQL table misses.

### Does PostgreSQL partitioning scale writes across servers?

No. [PostgreSQL's docs](https://www.postgresql.org/docs/current/ddl-partitioning.html) describe partitioning as splitting one logical table into smaller physical pieces. On one server those pieces share the same CPU and disk, so write capacity grows only when a sharding layer places partitions on separate nodes.

### Can I mix SQL and NoSQL in one system?

Yes, with a queue between them feeding each store. The cost is keeping the two stores in step: lag, duplicate deliveries that need idempotent consumers, and a repair path when they disagree. Our [dual write vs outbox comparison](https://cogore.com/vs/dual-write-vs-outbox) runs both ways of feeding two stores.

## How to test SQL vs NoSQL for high write throughput on a board

Turn the estimate into a run. On [level 1](https://cogore.com/play/signal-01), set a write rate, start the simulation and see which part glows hot first. Fix that part with a partition, a queue or a different engine, then rerun. When several designs pass, keep the cheaper one.

That loop settles sql vs nosql for high write throughput on your own numbers. The [level map](https://cogore.com/map) lists the Store and Queue worlds, which hold the storage-engine and queue levels.

## Sources

[Transactions - MongoDB Manual](https://www.mongodb.com/docs/manual/core/transactions/) · [PostgreSQL Documentation: Write-Ahead Logging (WAL)](https://www.postgresql.org/docs/current/wal-intro.html) · [Storage Engine | Apache Cassandra Documentation](https://cassandra.apache.org/doc/latest/cassandra/architecture/storage-engine.html) · [Write Ahead Log (WAL) · facebook/rocksdb Wiki](<https://github.com/facebook/rocksdb/wiki/Write-Ahead-Log-(WAL)>) · [PostgreSQL Documentation: Write Ahead Log settings](https://www.postgresql.org/docs/current/runtime-config-wal.html) · [PostgreSQL Documentation: Asynchronous Commit](https://www.postgresql.org/docs/current/wal-async-commit.html) · [Best practices for designing and using partition keys…](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/bp-partition-key-design.html) · [Table Partitioning - PostgreSQL Documentation](https://www.postgresql.org/docs/current/ddl-partitioning.html). Every other source is linked where the article cites it.
