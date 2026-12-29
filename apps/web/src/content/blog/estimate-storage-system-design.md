---
description: "How to estimate storage for a system design: multiply records per day by bytes per record, retention, copies and overhead. Learn the steps, then check writes."
faq:
  - answer: "A storage estimate should land at the right order of magnitude, and every assumption behind it should be shown. A result of 40 TB that a reviewer can trace line by line is more useful than \"38.6 TB\" built on hidden inputs."
    question: How accurate should a storage estimate be?
  - answer: "Compression should be counted only as a labeled assumption, such as \"2x smaller\", in a storage estimate. Compression costs CPU on every write and read, so the estimate should name that cost right next to the saving, where a reviewer can weigh the two together."
    question: Should I count compression in the estimate?
  - answer: When traffic numbers are missing, state an assumed user count and an assumed number of writes per user, then show how the total storage scales with each one. Doubling either input doubles storage, so the reader sees which guess matters most.
    question: What if the traffic numbers are missing?
image: /blog/estimate-storage-system-design/featured-1cfa22e95721.webp
image_alt: A man standing at a desk covered in system design blueprints, with holographic data and monitors showing server architecture.
publishDate: "2026-12-06"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/estimate-storage-system-design#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q66221\",\"@type\":\"Thing\",\"description\":\"storage of digital data readable by computers\",\"name\":\"Computer data storage\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Computer_data_storage\",\"https://www.wikidata.org/wiki/Q66221\",\"https://www.google.com/search?kgmid=/m/01m9s\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q3414243\",\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-06\",\"description\":\"How to estimate storage for a system design: multiply records per day by bytes per record, retention, copies and overhead. Learn the steps, then check writes.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A storage estimate should land at the right order of magnitude, and every assumption behind it should be shown. A result of 40 TB that a reviewer can trace line by line is more useful than \\\"38.6 TB\\\" built on hidden inputs.\"},\"name\":\"How accurate should a storage estimate be?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Compression should be counted only as a labeled assumption, such as \\\"2x smaller\\\", in a storage estimate. Compression costs CPU on every write and read, so the estimate should name that cost right next to the saving, where a reviewer can weigh the two together.\"},\"name\":\"Should I count compression in the estimate?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"When traffic numbers are missing, state an assumed user count and an assumed number of writes per user, then show how the total storage scales with each one. Doubling either input doubles storage, so the reader sees which guess matters most.\"},\"name\":\"What if the traffic numbers are missing?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q5300\",\"@type\":\"Thing\",\"description\":\"central computer component that executes instructions\",\"name\":\"Central processing unit\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Central_processing_unit\",\"https://www.wikidata.org/wiki/Q5300\",\"https://www.google.com/search?kgmid=/m/01lr2\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2493\",\"@type\":\"Thing\",\"description\":\"process of encoding information using fewer bits than the original representation\",\"name\":\"Data compression\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Data_compression\",\"https://www.wikidata.org/wiki/Q2493\",\"https://www.google.com/search?kgmid=/m/0279m\"]}],\"name\":\"How to estimate storage for a system design\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/COjwr4CsRDfzh_4HfZIxIU52KEAGRm8G.webp\"},\"url\":\"https://cogore.com/blog/estimate-storage-system-design\"},{\"@id\":\"https://cogore.com/blog/estimate-storage-system-design#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q66221\"},{\"@id\":\"https://www.wikidata.org/wiki/Q3414243\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Prefixes for binary multiples (NIST)\",\"url\":\"https://physics.nist.gov/cuu/Units/binary.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Database Page Layout\",\"url\":\"https://www.postgresql.org/docs/current/storage-page-layout.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Numeric Types\",\"url\":\"https://www.postgresql.org/docs/current/datatype-numeric.html\"},{\"@type\":\"CreativeWork\",\"name\":\"hdfs-default.xml, Apache Hadoop\",\"url\":\"https://hadoop.apache.org/docs/stable/hadoop-project-dist/hadoop-hdfs/hdfs-default.xml\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-06\",\"description\":\"How to estimate storage for a system design: multiply records per day by bytes per record, retention, copies and overhead. Learn the steps, then check writes.\",\"headline\":\"How to estimate storage for a system design\",\"image\":\"https://api.birchseek.com/m/COjwr4CsRDfzh_4HfZIxIU52KEAGRm8G.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/estimate-storage-system-design#webpage\"},\"keywords\":[\"how to estimate storage for a system design\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/estimate-storage-system-design#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"},{\"@id\":\"https://www.wikidata.org/wiki/Q5300\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2493\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1413},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - storage estimation
  - system design
  - capacity planning
  - replication
  - data retention
  - write throughput
title: How to estimate storage for a system design
updatedDate: "2026-12-27"
---

**Knowing how to estimate storage for a system design comes down to one chain of arithmetic: multiply new records per day by bytes per record, then by retention days and the replication factor, and add overhead for indexes and backups. Then check that the disks can absorb the write rate as well as hold the bytes.**

Design reviews reach the database and ask how much disk it needs. "A few TB" gets a nod, and nobody can check it. That's the gap a worked estimate closes.

Working the steps gives three numbers a reviewer can trace: a total in GB or TB, a node count and a monthly cost in USD/mo.

> **Key Takeaways**
> - Stored size exceeds payload size: row headers, page slack and indexes all add bytes.
> - Size blobs and metadata separately, since one upload can outweigh thousands of small rows.
> - A retention window caps the total at a steady-state size. With no window, storage grows without limit.
> - A disk can hold the data and still fail on write rate, so check both.

## How do you estimate storage for a system design, step by step?

Here's how to estimate storage for a system design: run one chain of multiplications in which every line carries a unit and request counts stay apart from stored bytes.

![Illustration for How do you estimate storage for a system design, step by step?](/blog/estimate-storage-system-design/image-1-b89950521853.webp)

```text
records/day = daily users x share who write x writes per writer
bytes/day   = records/day x bytes/record
stored      = bytes/day x retention days x copies x overhead factor
```

1. Fix the unit convention.
2. Count new records per day.
3. Size one record from the schema.
4. Multiply bytes/day by retention days to get one copy at steady state.
5. Multiply by the number of copies, since each replica stores everything again.
6. Apply one overhead factor for indexes and backups to reach the total.

NIST lists [kibi, mebi and gibi](https://physics.nist.gov/cuu/Units/binary.html) as binary prefixes, separate from the SI prefixes. Here kB, MB and GB are powers of 1,000.

Mixing in powers of 1,024 inflates the answer by 2.4% at kilo (1.024), 4.9% at mega (1.024^2), 7.4% at giga and 10% at tera.

Records per day come from daily users times the share who write times writes per writer. The read/write ratio sets requests per second only, because reads add no bytes. The usual mistake is multiplying every user by a per-user size.

Record size comes from the schema. PostgreSQL's data types page lists [bigint at 8 bytes](https://www.postgresql.org/docs/current/datatype-numeric.html) and [timestamp at 8 bytes](https://www.postgresql.org/docs/current/datatype-datetime.html).

Its [page layout chapter](https://www.postgresql.org/docs/current/storage-page-layout.html) adds a tuple header of 23 bytes on most machines and a 4-byte item identifier per row, on 8 kB pages. Each index also keeps its own copy of the key columns, so a narrow row with three indexes can carry more index bytes than payload.

```text
INPUTS (illustrative, not facts)
daily users        = 1,000,000 users/day
share who write    = 10%        -> 100,000 writers/day
writes per writer  = 5 records  -> 500,000 records/day
read/write ratio   = 100:1      -> 50,000,000 reads/day (requests only, 0 bytes)
bytes per record   = 8 + 8 + 8 + 160 (text) = 184 payload
                     + 23 header + 4 item id = 211 -> 200 B
retention          = 365 days
copies             = 3
overhead factor    = 1.5

bytes/day = 500,000 x 200 B   = 100 MB/day
retained  = 100 MB x 365      = 36.5 GB
copies    = 36.5 GB x 3       = 109.5 GB
overhead  = 109.5 GB x 1.5    = 164 GB
total     ~ 10^2 GB (100 GB)
```

As a sanity check, an 8 kB page holds about 8,192 / 211 = 38 of these rows, which fits a row this narrow.

## Why do retention, replication and blobs change the total?

When you work out how to estimate storage for a system design, retention, replication and blobs each multiply the bytes you keep, and each buys something in return.

Retention sets the steady-state size.

Stored size rises until the window fills, then levels off. With no window, it grows every day.

Assume 200,000 records/day at 1 KB each, which is 200 MB/day:

```text
no window, 1 year:   200 MB/day x 365  = 73 GB   x 3 copies = 219 GB
no window, 5 years:  200 MB/day x 1825 = 365 GB  x 3 copies = 1,095 GB
30-day window:       200 MB/day x 30   = 6 GB    x 3 copies = 18 GB (flat)
```

Assume disks stay under 70% full. Then 219 GB of data needs about 313 GB of disk.

Replication stores each byte several times. [HDFS ships a `dfs.replication` setting](https://hadoop.apache.org/docs/stable/hadoop-project-dist/hadoop-hdfs/hdfs-default.xml), described as the default block replication, and its default is 3.

Copies add durability and read capacity, and storage grows in proportion: 3 copies means 3x the bytes.

Blobs need their own line. Metadata is rows per day times bytes per row. A blob estimate is objects per day times bytes per object, and it needs an assumed average object size.

If 5% of the 200,000 daily records carry a 2 MB image, that's 10,000 x 2 MB = 20 GB/day, 100 times the 200 MB of metadata. One upload outweighs 2,000 rows.

Indexes speed reads and add bytes. Compression saves bytes and costs CPU.

The copy count and the split across nodes come from replication and partitioning, both covered on the [concepts index](https://cogore.com/learn). The [challenges index](https://cogore.com/challenges) lists multi-stage problems where blobs dominate, such as [Dropbox-style file sync](https://cogore.com/c/dropbox-sync).

## How do you check a storage estimate against disks and write rates?

A storage estimate holds up only when the total converts into disks or nodes and the peak write rate fits that same hardware. Data can fit on a disk that can't keep up with the writes.

1. Divide the total, with headroom, by usable disk size. Assume 100 GB/day for 7 days: that is 700 GB, times 3 copies is 2.1 TB, plus 30% headroom is about 2.7 TB. One 4 TB disk holds it. Don't divide by the label size; divide by usable space.
2. Convert writes per day to rates at peak. Assume the peak is 3x the average:

```text
100,000,000 writes/day / 86,400 s = ~1,200 req/s average
1,200 req/s x 3 peak             = ~3,500 req/s
3,500 req/s x 1 KB               = ~3.5 MB/s
```

3. Compare with write capacity. Read the disk and database write limits from cogore.com/numbers. Assume one database node answers 1,000 writes/s: 3,500 req/s reach it, so the node saturates while the disk still has room.
4. Add nodes or split the load. 3,500 / 1,000 means 4 nodes, though 1 disk holds the bytes. [Partitioning](https://cogore.com/learn/partitioning) by key sends each node about 875 req/s.

For USD/mo, multiply disks and nodes by the monthly prices on cogore.com/numbers. Those prices are Cogore's own and don't match a specific cloud provider.

Each multiplier you cut makes the design cheaper and costs something. Two copies instead of three shrink 2.1 TB to 1.4 TB but lower durability. Three days of retention instead of 7 cut history by more than half.

Re-run steps 1 to 3 after each change. Keep the cheapest design that still passes, since that's the one a reviewer can trace and defend.

That's the last step in how to estimate storage for a system design: the result is an order-of-magnitude plan, not a guarantee. An estimate does not prove that one machine or database can carry the load.

## Frequently asked questions

### How accurate should a storage estimate be?

Aim for the right order of magnitude and show every assumption. A result of 40 TB that a reviewer can trace line by line is more useful than "38.6 TB" built on hidden inputs.

### Should I count compression in the estimate?

Count it only as a labeled assumption, such as "2x smaller". Compression costs CPU on every write and read, so name that cost next to the saving.

### What if the traffic numbers are missing?

State an assumed user count and writes per user, then show how the total scales with each. Doubling either input doubles storage, so the reader sees which guess matters most.

## Try the estimate on a live board

Open the [level map](https://cogore.com/map) and pick an Estimate level, where you answer with one number and the simulator checks it.

To test your own numbers, place parts on a free board in the [system design sandbox](https://cogore.com/sandbox). To start from the beginning, [play level 1](https://cogore.com/play/signal-01) and watch the first part saturate.

## Sources

[Prefixes for binary multiples (NIST)](https://physics.nist.gov/cuu/Units/binary.html) · [PostgreSQL Documentation: Numeric Types](https://www.postgresql.org/docs/current/datatype-numeric.html) · [PostgreSQL Documentation: Database Page Layout](https://www.postgresql.org/docs/current/storage-page-layout.html) · [hdfs-default.xml, Apache Hadoop](https://hadoop.apache.org/docs/stable/hadoop-project-dist/hadoop-hdfs/hdfs-default.xml)

Facts checked on 3 December 2026 against 4 sources.
