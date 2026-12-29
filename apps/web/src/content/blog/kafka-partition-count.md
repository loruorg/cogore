---
description: How to size a Kafka partition count? Divide target MB/s by the slower per-partition rate, add 1.5x headroom and round to fit consumers. Learn the steps.
faq:
  - answer: Divide the target MB/s by the lower of the per-partition producer rate and consumer rate, multiply by a growth factor, then round up to a number that divides evenly across your expected consumers. Check the result against file handle, failover and memory costs, because growing the count later remaps keys.
    question: What is the right Kafka partition count for a topic?
  - answer: Too few partitions in a topic cause consumer lag to grow. A consumer group gives each partition to one member, so only as many consumers work as there are partitions. Consumers beyond the partition count have no partition to read from, so adding more of them does not reduce the lag.
    question: What happens if a topic has too few partitions?
  - answer: "A topic's throughput depends on its partition count because a partition is the unit of parallelism. Writes to different partitions run in parallel, so more partitions let more writes proceed at the same time. That frees hardware for costly work such as compression."
    question: "Why does partition count set a topic's throughput?"
image: /blog/kafka-partition-count/featured-dc7b499cd899.webp
image_alt: A person stands overlooking an intersection of multiple pathways carrying glowing cubes through an abstract structure.
publishDate: "2026-12-28"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/kafka-partition-count#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\",\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1383412\",\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]}],\"datePublished\":\"2026-12-28\",\"description\":\"How to size a Kafka partition count? Divide target MB/s by the slower per-partition rate, add 1.5x headroom and round to fit consumers. Learn the steps.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Divide the target MB/s by the lower of the per-partition producer rate and consumer rate, multiply by a growth factor, then round up to a number that divides evenly across your expected consumers. Check the result against file handle, failover and memory costs, because growing the count later remaps keys.\"},\"name\":\"What is the right Kafka partition count for a topic?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Too few partitions in a topic cause consumer lag to grow. A consumer group gives each partition to one member, so only as many consumers work as there are partitions. Consumers beyond the partition count have no partition to read from, so adding more of them does not reduce the lag.\"},\"name\":\"What happens if a topic has too few partitions?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A topic's throughput depends on its partition count because a partition is the unit of parallelism. Writes to different partitions run in parallel, so more partitions let more writes proceed at the same time. That frees hardware for costly work such as compression.\"},\"name\":\"Why does partition count set a topic's throughput?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q232661\",\"@type\":\"Thing\",\"description\":\"programming paradigm in which many calculations or the execution of processes are carried out simultaneously\",\"name\":\"Parallel computing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Parallel_computing\",\"https://www.wikidata.org/wiki/Q232661\",\"https://www.google.com/search?kgmid=/g/121w6sj7\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q94758727\",\"@type\":\"Organization\",\"description\":\"American multinational technology corporation\",\"name\":\"Confluent\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Confluent\",\"https://www.wikidata.org/wiki/Q94758727\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q183427\",\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2493\",\"@type\":\"Thing\",\"description\":\"process of encoding information using fewer bits than the original representation\",\"name\":\"Data compression\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Data_compression\",\"https://www.wikidata.org/wiki/Q2493\",\"https://www.google.com/search?kgmid=/m/0279m\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q180160\",\"@type\":\"Thing\",\"description\":\"data about data\",\"name\":\"Metadata\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Metadata\",\"https://www.wikidata.org/wiki/Q180160\",\"https://www.google.com/search?kgmid=/m/05451\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1060813\",\"@type\":\"Thing\",\"description\":\"abstract indicator (handle) used to access a file or other input/output resource\",\"name\":\"File descriptor\",\"sameAs\":[\"https://en.wikipedia.org/wiki/File_descriptor\",\"https://www.wikidata.org/wiki/Q1060813\",\"https://www.google.com/search?kgmid=/m/02w2k2\"]}],\"name\":\"How to size a kafka partition count for 100 MB/s\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/QJYIzEKNHZ_hsQ27oqqzilN-ZZ1ObeHh.webp\"},\"url\":\"https://cogore.com/blog/kafka-partition-count\"},{\"@id\":\"https://cogore.com/blog/kafka-partition-count#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1383412\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Choosing a partition count and scaling consumer pods\",\"url\":\"https://www.savemycert.com/revision/confluent-certified-developer-for-apache-kafka/kafka-client-tuning-scaling-deployment-ccdak/choosing-a-partition-count-and-scaling-consumer-pods/\"},{\"@type\":\"CreativeWork\",\"name\":\"Choose and Change the Partition Count in Kafka - Confluent\",\"url\":\"https://docs.confluent.io/kafka/operations-tools/partition-determination.html\"},{\"@type\":\"CreativeWork\",\"name\":\"How to Choose the Number of Topics/Partitions in a Kafka Cluster?\",\"url\":\"https://www.confluent.io/blog/how-choose-number-topics-partitions-kafka-cluster/\"},{\"@type\":\"CreativeWork\",\"name\":\"KIP-500: Replace ZooKeeper with a Self-Managed Metadata Quorum\",\"url\":\"https://cwiki.apache.org/confluence/display/KAFKA/KIP-500%3A+Replace+ZooKeeper+with+a+Self-Managed+Metadata+Quorum\"},{\"@type\":\"CreativeWork\",\"name\":\"How to Choose the Right Number of Partitions in Kafka\",\"url\":\"https://www.enggnotes.com/posts/kafka-choosing-partition-count.html\"}],\"dateModified\":\"2026-12-28\",\"datePublished\":\"2026-12-28\",\"description\":\"How to size a Kafka partition count? Divide target MB/s by the slower per-partition rate, add 1.5x headroom and round to fit consumers. Learn the steps.\",\"headline\":\"How to size a kafka partition count for 100 MB/s\",\"image\":\"https://api.birchseek.com/m/QJYIzEKNHZ_hsQ27oqqzilN-ZZ1ObeHh.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/kafka-partition-count#webpage\"},\"keywords\":[\"how to size a kafka partition count\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/kafka-partition-count#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q232661\"},{\"@id\":\"https://www.wikidata.org/wiki/Q94758727\"},{\"@id\":\"https://www.wikidata.org/wiki/Q183427\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2493\"},{\"@id\":\"https://www.wikidata.org/wiki/Q180160\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1060813\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1527},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"email\":\"contact@cogore.com\",\"image\":{\"@id\":\"https://cogore.com/#logo\"},\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"legalName\":\"Internet Technology Services LLC\",\"logo\":{\"@id\":\"https://cogore.com/#logo\",\"@type\":\"ImageObject\",\"contentUrl\":\"https://cogore.com/icons/chip-512.png\",\"url\":\"https://cogore.com/icons/chip-512.png\"},\"name\":\"Cogore\",\"sameAs\":[\"https://github.com/zhom/cogore\"],\"url\":\"https://cogore.com/\"}]}"
tags:
  - kafka
  - partitions
  - consumer groups
  - throughput
  - capacity planning
title: How to size a kafka partition count for 100 MB/s
---

**How to size a Kafka partition count: [divide the target throughput](https://www.savemycert.com/revision/confluent-certified-developer-for-apache-kafka/kafka-client-tuning-scaling-deployment-ccdak/choosing-a-partition-count-and-scaling-consumer-pods/) (MB/s) by the slower of the per-partition producer rate p and consumer rate c (MB/s per partition), multiply by a growth factor such as 1.5, then round up to a number that splits evenly across your expected consumers. Growing the count later remaps keys on keyed topics.**

You choose a partition count when you create the topic, and a wrong guess costs you in both directions. Too few partitions build lag. Too many partitions cost broker resources you don't use.

The running case assumes a target of 100 MB/s into one topic. It's an assumption, not a measurement. With it, you can size a count, compare three candidates and name what breaks when the guess is wrong.

> **Key Takeaways**
> - Measure the consumer rate c on your own handlers: in the running case it sets the minimum, not the producer rate.
> - A count that divides evenly, such as 12 or 16, keeps load even as the group resizes.
> - More partitions never fix a hot key: that key's records all land in one partition.
> - Extra partitions cost file handles, failover time, memory and latency, so pick the cheapest count that passes.

## How to size a Kafka partition count from a target in MB/s?

You size a Kafka partition count from a target in MB/s by dividing it by what one partition and one consumer can handle, then adding headroom and rounding to fit the consumer group. The figures here are assumptions, not measurements: t = 100 MB/s, p = 25 MB/s, c = 10 MB/s.

![Illustration for How to size a Kafka partition count from a target in MB/s?](/blog/kafka-partition-count/image-1-5203dc2bc451.webp)

1. State t. Write the target in MB/s: t = 100 MB/s.
2. Take p and c. p is what one partition accepts from producers, and c is what one consumer processes. Measure both on your own hardware, because a guessed c is the usual source of a wrong count.
3. Compute the minimum. [The starting formula](https://www.savemycert.com/revision/confluent-certified-developer-for-apache-kafka/kafka-client-tuning-scaling-deployment-ccdak/choosing-a-partition-count-and-scaling-consumer-pods/) is max(t/p, t/c). The result is the smallest count that carries t.
4. Multiply by a growth factor. This step and the next are Cogore's own method, not part of that formula. A factor of 1.5 gives room for traffic growth.
5. Round up to fit the group. [Confluent's partition-count doc](https://docs.confluent.io/kafka/operations-tools/partition-determination.html) says you can have "up to one consumer instance per partition (within a consumer group); any more will be idle." Pick a count that divides across the consumer counts you expect.

```text
target      t = 100 MB/s
producers   p =  25 MB/s per partition   100 / 25 =  4
consumers   c =  10 MB/s per partition   100 / 10 = 10
minimum     max(4, 10) = 10   (consumer side limits)
growth      10 x 1.5 = 15
round up    16  (splits across 1, 2, 4, 8 or 16 consumers)
```

The consumer group saturates first. With 8 partitions and c = 10 MB/s, the group reads 80 MB/s. The other 20 MB/s builds as lag, which is 1,200 MB per minute (20 MB/s x 60 s).

The [partitioning concept page](https://cogore.com/learn/partitioning) shows how a topic splits that load across partitions.

## What sets the per-partition producer and consumer rate?

The per-partition producer rate p comes from your producer settings, and the per-partition consumer rate c comes from your handler code. Measure both on your own setup, because a figure from another cluster won't transfer.

On the producer side, `batch.size`, `linger.ms`, `compression.type` and `acks` each change how fast one partition accepts data. A higher replication factor adds follower traffic for every partition. Change one setting at a time and record MB/s per partition.

The consumer rate follows per-message processing time. Records per second is 1 divided by that time, and c is records per second times bytes per record.

If a handler takes 10 ms per message, one consumer reads 100 records/s. At 1,000 bytes per record, c is 0.1 MB/s. A handler that calls a database usually makes c the smaller of the two rates.

 

## How to size a Kafka partition count with headroom, not excess

For a 100 MB/s topic, 16 partitions fit best: 10 leaves zero spare and 120 is far beyond the need.

| Option (scenario assumption) | What saturates | How it fails | Trade-off |
| --- | --- | --- | --- |
| 10 partitions | Each consumer, no spare | Any growth builds lag; a later increase breaks key order | Fewest files and clients |
| 16 partitions | Nothing at 100 MB/s | Fails only if load outgrows the spare | 60% above the minimum; fits 8 or 16 consumers |
| 120 partitions | Nothing, far beyond the need | Slower failover, more memory and latency | Cost with no gain |

At 10 partitions, one slow consumer is enough to fall behind. If each consumer handles 10 MB/s and one slows to 8 MB/s, 2 MB/s of lag builds, or 120 MB per minute.

[Confluent's blog post on choosing partition counts](https://www.confluent.io/blog/how-choose-number-topics-partitions-kafka-cluster/) lists the costs of more partitions: more open file handles, more unavailability after a broker failure, higher end-to-end latency and more client memory. At 120 partitions you pay all four for throughput you don't need.

Failover cost scales with the partitions a broker leads. [KIP-500 tracks the change](https://cwiki.apache.org/confluence/display/KAFKA/KIP-500%3A+Replace+ZooKeeper+with+a+Self-Managed+Metadata+Quorum): ZooKeeper mode was removed in Kafka 4.0, so controller failover and leader election now run through the KRaft metadata quorum, and every partition the failed broker led needs a new leader.

Choose 10 only for a load that won't grow. Choose 16 for growing traffic and a group of 8 or 16 consumers. Reserve 120 for a measured target far above 100 MB/s.

## Why does a keyed topic lock in its partition count?

A keyed topic locks in its partition count because a key's partition depends on that count. A hash-based partitioner computes the key's hash modulo the number of partitions, as the [partitioning concept page](https://cogore.com/learn/partitioning) shows. [Raising the count later](https://www.savemycert.com/revision/confluent-certified-developer-for-apache-kafka/kafka-client-tuning-scaling-deployment-ccdak/choosing-a-partition-count-and-scaling-consumer-pods/) remaps keys to new partitions, which breaks per-key order.

If the hash of `user-42` is 20 (an assumed value), then 20 mod 6 = 2 on a 6-partition topic. Now raise the count:

```text
kafka-topics.sh --bootstrap-server localhost:9092 --alter --topic orders --partitions 12
```

The same key now gives 20 mod 12 = 8. New records for `user-42` go to partition 8, while old ones still sit in partition 2. A consumer can read the new record first, so per-key order breaks. The same arithmetic drives [modulo hashing across servers](https://cogore.com/blog/modulo-hashing).

More partitions don't fix a hot key. With 16 partitions, one key still hashes to one partition, so one consumer sees that key's whole rate. If the key sends more than that consumer can process, lag grows by the difference.

The fix is a better key, or a salted key: append a number from 0 to 3 so the key spreads over up to 4 partitions. You lose strict order for that key across the salt values.

## How many consumers can a partition count feed?

A partition count feeds at most that many consumers in one group, because [Kafka hands each partition](https://www.savemycert.com/revision/confluent-certified-developer-for-apache-kafka/kafka-client-tuning-scaling-deployment-ccdak/choosing-a-partition-count-and-scaling-consumer-pods/) to a single consumer. With 16 partitions, a group of 20 consumers leaves 4 of them idle.

Below that cap, an uneven split overloads the consumers that get an extra partition. Spread 16 partitions across 6 consumers and the split is 3, 3, 3, 3, 2, 2, so the busiest consumer carries 3 of the 16 partitions' load.

12 partitions divide evenly across 1, 2, 3, 4, 6 or 12 consumers, so each one carries the same share.

That's how to size a Kafka partition count for a group: start from the group sizes you expect to run, then check the count against the throughput figure. The [partitioning and sharding concepts](https://cogore.com/learn) cover the mechanics, and the [level map](https://cogore.com/map) has partition-sizing cases to try on a board in the deterministic simulation.

## Frequently asked questions

### What is the right Kafka partition count for a topic?

Divide the target MB/s by the lower of the per-partition producer rate and consumer rate, multiply by a growth factor, then round up to a number that divides evenly across your expected consumers. Check the result against file handle, failover and memory costs, because [growing the count later](https://www.savemycert.com/revision/confluent-certified-developer-for-apache-kafka/kafka-client-tuning-scaling-deployment-ccdak/choosing-a-partition-count-and-scaling-consumer-pods/) remaps keys.

### What happens if a topic has too few partitions?

[Consumer lag grows](https://www.enggnotes.com/posts/kafka-choosing-partition-count.html). A group gives each partition to one member, so only as many consumers work as there are partitions.

### Why does partition count set a topic's throughput?

A partition is [the unit of parallelism](https://docs.confluent.io/kafka/operations-tools/partition-determination.html), so writes to different partitions run in parallel. That frees hardware for costly work such as compression.

## Try your partition count on a Cogore board

That's how to size a Kafka partition count for your own load: pick a target, measure p and c on your handlers, and run the same arithmetic before you create the topic.

Then run the loop of target, saturation and fix in [the first level](https://cogore.com/play/signal-01), and build a partitioned board in the [sandbox](https://cogore.com/sandbox) to watch lag appear when your count is too low.

## Sources

[Choosing a partition count and scaling consumer pods](https://www.savemycert.com/revision/confluent-certified-developer-for-apache-kafka/kafka-client-tuning-scaling-deployment-ccdak/choosing-a-partition-count-and-scaling-consumer-pods/) · [Choose and Change the Partition Count in Kafka - Confluent](https://docs.confluent.io/kafka/operations-tools/partition-determination.html) · [How to Choose the Number of Topics/Partitions in a Kafka…](https://www.confluent.io/blog/how-choose-number-topics-partitions-kafka-cluster/) · [KIP-500: Replace ZooKeeper with a Self-Managed Metadata…](https://cwiki.apache.org/confluence/display/KAFKA/KIP-500%3A+Replace+ZooKeeper+with+a+Self-Managed+Metadata+Quorum) · [How to Choose the Right Number of Partitions in Kafka](https://www.enggnotes.com/posts/kafka-choosing-partition-count.html)

Facts checked on 25 December 2026 against 5 sources.
