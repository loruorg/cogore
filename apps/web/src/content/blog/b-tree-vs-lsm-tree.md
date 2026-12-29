---
description: "B tree vs LSM tree: which is better? Pick an LSM tree for write-heavy ingest and a B-tree for point reads. Compare write paths and disk costs, then test."
faq:
  - answer: Neither structure wins everywhere. Choose an LSM tree for write-heavy ingest where sequential writes matter, and a B-tree for read-heavy point lookups and in-place updates. Pick the cheaper design that still meets your p99, error rate and USD/mo targets, and check it against your own workload.
    question: Which is better, a B-tree or an LSM tree?
  - answer: LSM trees are not always faster for writes. They buffer writes in memory and flush them to disk in bulk, which makes writes cheap but reads more expensive. Compaction still costs disk writes in the background, so if it falls behind your writes/s, writes stall.
    question: Is an LSM tree always faster for writes?
  - answer: The B-tree is the most widely used indexing data structure in almost all relational databases. For any other engine, read its official docs for the structure and the compaction options it provides. Our B-tree vs LSM tree comparison runs both on one load.
    question: Which databases use a B-tree and which use an LSM tree?
  - answer: "Hardware shifts the trade-off, so SSDs can change the choice. Qiao et al. argue that storage with built-in transparent compression changes the battlefield between the two structures, which older advice judged on LSM's space use and the extra writes it causes. Re-measure on your own disks before trusting a rule of thumb."
    question: Do SSDs change the choice?
image: /blog/b-tree-vs-lsm-tree/featured-ff91cbd43bde.webp
image_alt: "Illustration for B tree vs LSM tree: How to pick by workload"
publishDate: "2026-11-20"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/b-tree-vs-lsm-tree#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q677051\",\"@type\":\"Thing\",\"description\":\"a self-balancing, tree-based data structure, that allows read/write access in logarithmic time\",\"name\":\"B-tree\",\"sameAs\":[\"https://en.wikipedia.org/wiki/B-tree\",\"https://www.wikidata.org/wiki/Q677051\",\"https://www.google.com/search?kgmid=/m/01h9m\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q616639\",\"@type\":\"Thing\",\"description\":\"Free and open-source, distributed, wide column store, NoSQL database management system.\",\"name\":\"Apache Cassandra\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Cassandra\",\"https://www.wikidata.org/wiki/Q616639\",\"https://www.google.com/search?kgmid=/m/04f32m3\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-20\",\"description\":\"B tree vs LSM tree: which is better? Pick an LSM tree for write-heavy ingest and a B-tree for point reads. Compare write paths and disk costs, then test.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Neither structure wins everywhere. Choose an LSM tree for write-heavy ingest where sequential writes matter, and a B-tree for read-heavy point lookups and in-place updates. Pick the cheaper design that still meets your p99, error rate and USD/mo targets, and check it against your own workload.\"},\"name\":\"Which is better, a B-tree or an LSM tree?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"LSM trees are not always faster for writes. They buffer writes in memory and flush them to disk in bulk, which makes writes cheap but reads more expensive. Compaction still costs disk writes in the background, so if it falls behind your writes/s, writes stall.\"},\"name\":\"Is an LSM tree always faster for writes?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"The B-tree is the most widely used indexing data structure in almost all relational databases. For any other engine, read its official docs for the structure and the compaction options it provides. Our B-tree vs LSM tree comparison runs both on one load.\"},\"name\":\"Which databases use a B-tree and which use an LSM tree?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Hardware shifts the trade-off, so SSDs can change the choice. Qiao et al. argue that storage with built-in transparent compression changes the battlefield between the two structures, which older advice judged on LSM's space use and the extra writes it causes. Re-measure on your own disks before trusting a rule of thumb.\"},\"name\":\"Do SSDs change the choice?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q22908356\",\"@type\":\"Thing\",\"description\":\"high performance embedded database for key-value data\",\"name\":\"RocksDB\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RocksDB\",\"https://www.wikidata.org/wiki/Q22908356\",\"https://www.google.com/search?kgmid=/g/11clw82pvb\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q4167496\",\"@type\":\"Thing\",\"description\":\"phenomenon associated with solid state storage\",\"name\":\"Write amplification\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Write_amplification\",\"https://www.wikidata.org/wiki/Q4167496\",\"https://www.google.com/search?kgmid=/m/0c3v907\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q6666764\",\"@type\":\"Thing\",\"description\":\"data structure\",\"name\":\"Log-structured merge-tree\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Log-structured_merge-tree\",\"https://www.wikidata.org/wiki/Q6666764\",\"https://www.google.com/search?kgmid=/m/0r4qf5x\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2493\",\"@type\":\"Thing\",\"description\":\"process of encoding information using fewer bits than the original representation\",\"name\":\"Data compression\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Data_compression\",\"https://www.wikidata.org/wiki/Q2493\",\"https://www.google.com/search?kgmid=/m/0279m\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\",\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q850\",\"@type\":\"Thing\",\"description\":\"Open-source relational database management system\",\"name\":\"MySQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/MySQL\",\"https://www.wikidata.org/wiki/Q850\",\"https://www.google.com/search?kgmid=/m/04y3k\"]}],\"name\":\"B tree vs LSM tree: How to pick by workload\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/0rbruQMfU-a1ujvGSptF4fN9t8OVZSlQ.webp\"},\"url\":\"https://cogore.com/blog/b-tree-vs-lsm-tree\"},{\"@id\":\"https://cogore.com/blog/b-tree-vs-lsm-tree#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q677051\"},{\"@id\":\"https://www.wikidata.org/wiki/Q616639\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"B-Tree vs LSM-Tree - TiKV\",\"url\":\"https://tikv.org/deep-dive/key-value-engine/b-tree-vs-lsm/\"},{\"@type\":\"CreativeWork\",\"name\":\"Revisiting B+-tree vs. LSM-tree - USENIX\",\"url\":\"https://www.usenix.org/publications/loginonline/revisit-b-tree-vs-lsm-tree-upon-arrival-modern-storage-hardware-built\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Preset Options\",\"url\":\"https://www.postgresql.org/docs/current/runtime-config-preset.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Apache Cassandra Documentation: Storage Engine\",\"url\":\"https://cassandra.apache.org/doc/latest/cassandra/architecture/storage-engine.html\"},{\"@type\":\"CreativeWork\",\"name\":\"MySQL 8.0 Reference Manual: InnoDB Startup Options and System Variables\",\"url\":\"https://dev.mysql.com/doc/refman/8.0/en/innodb-parameters.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: B-Tree Indexes\",\"url\":\"https://www.postgresql.org/docs/current/btree.html\"},{\"@type\":\"CreativeWork\",\"name\":\"MySQL 8.0 Reference Manual: InnoDB Redo Log\",\"url\":\"https://dev.mysql.com/doc/refman/8.0/en/innodb-redo-log.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Write-Ahead Logging (WAL)\",\"url\":\"https://www.postgresql.org/docs/current/wal-intro.html\"},{\"@type\":\"CreativeWork\",\"name\":\"RocksDB Wiki: MemTable\",\"url\":\"https://github.com/facebook/rocksdb/wiki/MemTable\"},{\"@type\":\"CreativeWork\",\"name\":\"About | Cogore\",\"url\":\"https://cogore.com/about\"},{\"@type\":\"CreativeWork\",\"name\":\"B-tree vs LSM tree: the real difference | Cogore\",\"url\":\"https://cogore.com/blog/b-tree-vs-lsm-tree\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-20\",\"description\":\"B tree vs LSM tree: which is better? Pick an LSM tree for write-heavy ingest and a B-tree for point reads. Compare write paths and disk costs, then test.\",\"headline\":\"B tree vs LSM tree: How to pick by workload\",\"image\":\"https://api.birchseek.com/m/0rbruQMfU-a1ujvGSptF4fN9t8OVZSlQ.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/b-tree-vs-lsm-tree#webpage\"},\"keywords\":[\"b tree vs lsm tree\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/b-tree-vs-lsm-tree#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q22908356\"},{\"@id\":\"https://www.wikidata.org/wiki/Q4167496\"},{\"@id\":\"https://www.wikidata.org/wiki/Q6666764\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2493\"},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\"},{\"@id\":\"https://www.wikidata.org/wiki/Q850\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2837},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - b-tree
  - lsm tree
  - storage engines
  - compaction
  - database design
title: "B tree vs LSM tree: How to pick by workload"
updatedDate: "2026-12-27"
---

**In a b tree vs lsm tree choice, the default is simple: a B-tree updates pages in place and finds a key in a few page reads, while an LSM tree buffers writes and flushes them in bulk, so it absorbs write-heavy ingest better. Pick the cheaper design that still meets your p99, error rate and USD/mo targets.**

The choice gets hard when one small machine must carry either write-heavy ingest or read-heavy point lookups. [TiKV's key-value engine documentation](https://tikv.org/deep-dive/key-value-engine/b-tree-vs-lsm/) calls the B-tree and the LSM-tree the two most widely used data structures for data-intensive applications.

You'll be able to trace both write paths, work out how many bytes each write costs on disk, and choose by workload shape. The [B-tree vs LSM tree comparison](https://cogore.com/vs/b-tree-vs-lsm-tree) runs both on one load.

> **Key Takeaways**
> - A B-tree pays on every write through random page updates; an LSM tree stalls when compaction falls behind arriving writes.
> - LSM reads cost more because a lookup may check memory and several files, so read-heavy point lookups can favor the B-tree.
> - "B-tree reads, LSM writes" is a default. Storage hardware with [built-in transparent compression](https://www.usenix.org/publications/loginonline/revisit-b-tree-vs-lsm-tree-upon-arrival-modern-storage-hardware-built) changes the comparison.

## B tree vs LSM tree: what is the real difference?

A B-tree stores sorted keys in fixed-size pages and updates those pages in place, with a write-ahead log for recovery. An LSM tree buffers writes in memory, flushes them as immutable sorted files, and merges those files in the background through compaction.

![Illustration for B-tree vs LSM tree: what is the real difference?](/blog/b-tree-vs-lsm-tree/image-1-61920eb89c69.webp)

The B-tree favors reads and in-place updates. The LSM tree favors sequential writes.

A page is the unit that a B-tree reads and writes on disk.

[PostgreSQL's documentation](https://www.postgresql.org/docs/current/runtime-config-preset.html) says its block size defaults to 8192 bytes (8 KB), and [MySQL's documentation](https://dev.mysql.com/doc/refman/8.0/en/innodb-parameters.html) lists 16KB as the default InnoDB page size.

[PostgreSQL's btree index type](https://www.postgresql.org/docs/current/btree.html) and InnoDB indexes are both B-trees, so a write there rewrites a whole page.

An LSM tree works with sorted immutable files merged in the background. [Cassandra's storage engine documentation](https://cassandra.apache.org/doc/latest/cassandra/architecture/storage-engine.html) lists the write path as logging to the commit log, writing to the memtable, flushing the memtable, and storing data on disk in SSTables. A later compaction step merges those SSTables.

The b tree vs lsm tree trade-off follows from these two designs. A B-tree keeps data sorted on disk, so reads are fast and every write pays for that order. An LSM tree collects writes in memory and flushes them in bulk, so writes are cheap and reads cost more.

You will meet both again among the [system design concepts](https://cogore.com/learn) used to size a store for a workload.

## How do writes and reads travel through each structure?

A B-tree pays its random disk cost when it writes a dirty page back, while an LSM tree pushes its disk cost into flushes and compaction and pays more at read time. Each of the four paths puts that cost at a different step.

**B-tree write**

1. Append the change to the write-ahead log first. [PostgreSQL's WAL documentation](https://www.postgresql.org/docs/current/wal-intro.html) says WAL's central concept is that data file changes "must be written only after those changes have been logged." [InnoDB's redo log](https://dev.mysql.com/doc/refman/8.0/en/innodb-redo-log.html) does the same job for crash recovery. This append is sequential I/O.
2. Walk from the root to the leaf page that owns the key.
3. Change that page in the buffer pool, in memory. The page is now dirty.
4. Write the dirty page back later. This is random I/O, because the page sits wherever the key sorts. If the leaf is full, the engine splits it in two and updates the parent, which adds more random page writes.

**B-tree read**

1. Start at the root page and follow one child pointer per level.
2. Expect the upper levels to be cached, since they're few and hot.
3. Read the leaf page from disk if it isn't cached. A point read costs about one random page read.

**LSM write**

1. Append the write to the WAL (sequential).
2. Insert the key into the memtable. [The RocksDB wiki](https://github.com/facebook/rocksdb/wiki/MemTable) says new writes "always insert data to memtable." This step touches no disk.
3. Wait for the memtable to fill. The wiki says that once it is full, "it becomes immutable and replaced by a new memtable," and a background thread flushes it to an SSTable. The flush writes one sorted file sequentially.
4. Let compaction merge SSTables later. It rereads and rewrites data in the background. If it falls behind, files pile up and writes stall.

**LSM read**

1. Check the memtable first. The RocksDB wiki says reads must query it before the SST files "because data in memtable is newer."
2. Check the level 0 files. They can overlap in key range, so more than one may need a look.
3. Check one file per deeper level until the key turns up or the last level misses.
4. Skip files that can't hold the key. A bloom filter does that by reporting either that the key is definitely absent from a file or that it may be present.

You can run both paths under the same load in the [B-tree vs LSM tree comparison](https://cogore.com/vs/b-tree-vs-lsm-tree).

## B tree vs LSM tree: how much extra disk work does each do?

In b tree vs lsm tree terms, three ratios measure the extra work a design does beyond the data itself.

| Metric | B-tree | LSM tree | Usually wins |
| --- | --- | --- | --- |
| Extra writes | Whole page per small change, plus log | Data rewritten at each level | LSM tree |
| Extra reads | Few page reads per key | May check several files | B-tree |
| Extra space | Pages not full | Stale versions until compaction | LSM tree, but it shifts |

Extra writes means bytes written to storage per byte the application wrote. Extra reads means I/Os per lookup. Extra space means bytes stored per byte of live data. Each has a floor of 1.

Assume 6,000 updates/s, each changing one 128-byte record in a different 8,192-byte page. The application writes 6,000 × 128 = 768,000 B/s.

The B-tree writes 6,000 × 8,192 = 49,152,000 B/s of pages, about 49 MB/s, before the log write. That's 8,192 / 128 = 64 bytes of page write per byte changed.

This figure is an upper bound. Real loads land lower when one page write carries several changed records.

An LSM tree avoids that per-update page rewrite by batching writes in memory. Compaction brings the cost back. Leveled compaction rewrites data once per level, so the extra writes grow with the number of levels.

Reads split the other way. A B-tree lookup walks a few pages. An LSM lookup checks the memtable, then possibly several files.

Space has costs on both sides. B-tree pages aren't full, so stored bytes exceed live bytes. LSM files can hold stale versions of a key until compaction runs.

The drive changes these ratios. The [USENIX;login: article by Qiao et al.](https://www.usenix.org/publications/loginonline/revisit-b-tree-vs-lsm-tree-upon-arrival-modern-storage-hardware-built) says the LSM tree "could enable better storage space usage efficiency and lower write amplification." Its title adds that modern storage with built-in transparent compression "changes the battlefield".

If the drive compresses data itself, space and write costs move, so recheck old rules of thumb on your own hardware. The [B-tree vs LSM tree comparison](https://cogore.com/vs/b-tree-vs-lsm-tree) runs both designs on the same write load.

## How do LSM trees keep reads fast, and when do they lose?

An LSM tree keeps reads fast by skipping files with filters, merging files in the background, and caching hot blocks, and each of these costs memory, disk work or both.

A read has to check the memtable, then every Level 0 file, then one file per deeper level. Three levers shrink that list:

- Bloom filters. Each file carries a small bit array that answers "this key is definitely not here" or "maybe." A "maybe" that turns out wrong is a false positive and costs a wasted file read. The price is memory. At an assumed 10 bits per key and 100M keys, the filters take 1,000,000,000 bits, or 125 MB.
- Compaction. Size-tiered compaction merges files of similar size, so writes are cheap but many overlapping files pile up for reads to check. Leveled compaction keeps each level's files non-overlapping, so a read checks one file per level, but data gets rewritten each time it moves down a level. 
- Block cache. It keeps recently read blocks in RAM, so a repeated key skips the disk. It competes with the filters for the same memory.

Assume 1 memtable, 4 Level 0 files and 5 deeper levels with one file each. That's 1 + 4 + 5 = 10 places to check for one point lookup. A B-tree with its upper pages cached needs 1 leaf page read.

Filters close most of that gap. Assume a 1% false-positive rate. The 9 files that lack the key then add 9 × 0.01 = 0.09 expected wasted reads, so a hit costs about 1.09 reads against 1.

On a small machine where the filters don't fit in RAM, the same lookup can touch up to 10 files. The LSM tree loses on read-heavy point lookups with tight memory.

Filters also can't help a range scan, which must merge results from every overlapping file. The [B-tree vs LSM tree comparison](https://cogore.com/vs/b-tree-vs-lsm-tree) runs both designs on the same load, so you can see where the crossover falls.

## How do B-trees and LSM trees fail under load?

A B-tree fails when random page writes exceed what the disk absorbs, and an LSM tree fails when background compaction can't keep up with arriving writes. Every figure in this timeline is an assumption chosen to show the arithmetic.

1. **B-tree, 02:10: random page writes saturate the disk.** Assume 6,000 writes/s arrive and each dirties a different page, so the disk needs 6,000 page writes/s. A disk that sustains 4,000 random page writes/s falls 2,000/s behind, and the queue grows every second. Fix: slow the ingest or add write capacity.

2. **B-tree, 02:25: page splits add writes.** A full page splits in two, so one insert writes both halves plus the parent page, and the halves are left partly empty. At 1.5 page writes per insert, 4,000 inserts/s need 6,000 page writes/s, which the same disk can't absorb. Fix: the same as item 1, because the split cost scales with every insert.

3. **LSM tree, 02:40: compaction falls behind ingest.** Each flush adds a Level 0 file, and compaction must merge files out as fast as they arrive. If 20 MB/s of writes each get rewritten 10 times, compaction needs 200 MB/s of disk work. A 120 MB/s budget leaves 80 MB/s of backlog. Fix: raise the compaction budget or change the compaction style.

4. **LSM tree, 02:55: read tail latency climbs.** Every Level 0 file that piles up is one more file a lookup may have to check. The slowest lookups get slower first, so p99 rises while the median barely moves. Fix: clear the backlog, as in item 3.

5. **LSM tree, 03:10: write stalls.** Once the backlog passes the store's limit, the store slows or stops writes, and a 5 ms write waits on the merge. Fix: rate-limit writers to the compaction rate yourself, so writes slow gradually before the store forces a hard stop.

Cogore's [B-tree vs LSM tree comparison](https://cogore.com/vs/b-tree-vs-lsm-tree) runs both designs on a heavy metric write load, so you can watch which part saturates first.

## B tree vs LSM tree at 6,000 writes/s: which one passes?

The LSM store passes and the B-tree store falls behind when both take the same load of 6,000 metric writes/s on 1 vCPU.

| Criterion | B-tree store | LSM store |
| --- | --- | --- |
| Write path | Pages updated in place | Appended to a log, merged later |
| Cost of a write | Random disk work | Merge work deferred |
| Result at 6,000 writes/s | Falls behind | p99 near 25 ms |

The [B-tree vs LSM tree comparison](https://cogore.com/vs/b-tree-vs-lsm-tree) runs both designs against identical traffic. Its published result reads: "With 6,000 metric writes/s on 1 vCPU, the B-tree store falls behind and the LSM store keeps p99 near 25 ms."

[Cogore's About page](https://cogore.com/about) says the simulation is deterministic: "The same design always gets the same result."

The comparison page explains the split: "A B-tree updates pages in place, so each write can cost random disk work." It adds that an LSM tree "appends writes to a log and merges them later."

Take the worst case, where every B-tree write costs one random page update. Then 6,000 writes/s means 6,000 random disk operations each second, which leaves about 0.17 ms per write (1 s ÷ 6,000).

If the disk needs longer than that per write, arrivals exceed what it absorbs. The queue grows and p99 climbs.

The LSM store does less disk work while writes arrive, because it appends and merges later. At a different write rate the outcome can differ.

The B-tree store fits loads well below the rate where random page updates saturate the disk, with reads that need only a few page lookups. The LSM store fits sustained write-heavy ingest such as metrics, where the p99 target must hold at 6,000 writes/s.

You can rebuild both designs on an empty board in the [Cogore sandbox](https://cogore.com/sandbox) and raise the write rate until one of them fails.

## B tree vs LSM tree: which fits your workload?

Pick the LSM tree for write-heavy ingest and the B-tree for point reads and update-heavy rows, then check range scans against your latency target.

1. Write-heavy ingest: LSM tree. Each write goes to a log and a memtable, and flushes happen as sequential file writes. A B-tree pays a random page write for each key.
2. Point reads: B-tree. With the upper levels cached in memory, a lookup costs one leaf page read. An LSM tree may have to check several files, and each check costs a filter probe or a disk read.
3. Range scans: either, with a merge cost on the LSM side. Both keep keys in sorted order. A B-tree walks adjacent leaf pages. An LSM iterator merges results from every file that overlaps the range, so scan cost grows with the file count until compaction shrinks it.
4. Update-heavy rows: B-tree. It overwrites the page in place, so one row stays one row. An LSM tree writes a new version and keeps the old ones until compaction removes them, which costs disk space and extra read work in the meantime.

Compaction style, bloom filters and block cache size change how many files an LSM read touches. A drive that compresses data itself shifts the space and write costs as well, so measure on the disks you'll run.

Set targets first: p99 latency, error rate and USD/mo. Both designs run the same load in the [B-tree vs LSM tree comparison](https://cogore.com/vs/b-tree-vs-lsm-tree). For practice on storage engines, open the Store world on the [level map](https://cogore.com/map).

## Frequently asked questions

### Which is better, a B-tree or an LSM tree?

Neither wins everywhere. An LSM tree suits write-heavy ingest where sequential writes matter, and a B-tree suits read-heavy point lookups and in-place updates. Test both against your own workload and its targets.

### Is an LSM tree always faster for writes?

No. An LSM write skips the per-update page rewrite, but compaction still costs disk writes in the background. If compaction falls behind your writes/s, writes stall.

### Which databases use a B-tree and which use an LSM tree?

The B-tree is the most widely used indexing data structure in almost all relational databases. For any other engine, read its official docs for the structure and the compaction options it offers. The [B-tree vs LSM tree comparison](https://cogore.com/vs/b-tree-vs-lsm-tree) runs both on one load.

### Do SSDs change the choice?

Yes, hardware shifts the trade-off. [Qiao et al. argue](https://www.usenix.org/publications/loginonline/revisit-b-tree-vs-lsm-tree-upon-arrival-modern-storage-hardware-built) that storage with built-in transparent compression changes the battlefield between the two structures, which older advice judged on LSM's space use and write amplification. Re-measure on your own disks before trusting a rule of thumb.

## Next steps for choosing a storage engine

Three steps turn the b tree vs lsm tree choice into numbers you can check.

**Today:** Write down your writes/s, your read-to-write ratio and your p99 target.

**This week:** Work out the extra bytes written for your record size and page size. If a record is 100 bytes and a page is 4 KB, one in-place update rewrites roughly 40 times the data. Then check which part saturates first: disk writes, CPU or compaction.

**This month:** Rebuild the case on a board and compare designs against your targets and cost.

Start by [playing level 1](https://cogore.com/play/signal-01), where you find the part that saturates and fix it. When you want a bigger case, the [system design challenges](https://cogore.com/challenges) grow one design across several stages.

## Sources

[B-Tree vs LSM-Tree - TiKV](https://tikv.org/deep-dive/key-value-engine/b-tree-vs-lsm/) · [Revisiting B+-tree vs. LSM-tree - USENIX](https://www.usenix.org/publications/loginonline/revisit-b-tree-vs-lsm-tree-upon-arrival-modern-storage-hardware-built) · [PostgreSQL Documentation: Preset Options](https://www.postgresql.org/docs/current/runtime-config-preset.html) · [MySQL 8.0 Reference Manual: InnoDB Startup Options and…](https://dev.mysql.com/doc/refman/8.0/en/innodb-parameters.html) · [PostgreSQL Documentation: B-Tree Indexes](https://www.postgresql.org/docs/current/btree.html) · [Apache Cassandra Documentation: Storage Engine](https://cassandra.apache.org/doc/latest/cassandra/architecture/storage-engine.html) · [PostgreSQL Documentation: Write-Ahead Logging (WAL)](https://www.postgresql.org/docs/current/wal-intro.html) · [RocksDB Wiki: MemTable](https://github.com/facebook/rocksdb/wiki/MemTable). Every other source is linked where the article cites it.

Facts checked on 18 November 2026 against 11 sources.
