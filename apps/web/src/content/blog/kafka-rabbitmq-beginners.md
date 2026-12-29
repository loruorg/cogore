---
description: Kafka vs RabbitMQ for beginners? Pick RabbitMQ for task queues and flexible routing, Kafka for replay by several readers. Compare them with real backlog math.
faq:
  - answer: "Kafka no longer needs ZooKeeper. Current Kafka versions manage cluster metadata with KRaft, Kafka's own Raft-based controller, and Kafka 4.0 removed ZooKeeper mode. A new cluster needs no separate ZooKeeper ensemble, so a beginner setup has one fewer system to run."
    question: Does Kafka still need ZooKeeper?
  - answer: You can run both, and each broker keeps its own job. A service might send task messages to RabbitMQ and write events to a Kafka topic. That means two systems to monitor and upgrade, so add the second broker only when a target needs it.
    question: Can I run both brokers in one system?
  - answer: RabbitMQ supports more than AMQP. Its documentation says it supports several messaging protocols, directly and through plugins, including MQTT and STOMP. Which protocols a given install accepts depends on the plugins you enable, so two installs of RabbitMQ can accept different protocols.
    question: Is RabbitMQ limited to AMQP?
  - answer: "It depends on the job and your setup. For a plain task queue, RabbitMQ usually has less to configure, because there is one queue and no log layout to plan. For event history with several readers, Kafka's extra operating work buys the retained log."
    question: Which is easier for a first project to operate?
image: /blog/kafka-rabbitmq-beginners/featured-622ee9c9f8c2.webp
image_alt: Illustration for Should beginners pick kafka or RabbitMQ first?
publishDate: "2026-12-19"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/kafka-rabbitmq-beginners#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q2081413\",\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\",\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]}],\"datePublished\":\"2026-12-19\",\"description\":\"Kafka vs RabbitMQ for beginners? Pick RabbitMQ for task queues and flexible routing, Kafka for replay by several readers. Compare them with real backlog math.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Kafka no longer needs ZooKeeper. Current Kafka versions manage cluster metadata with KRaft, Kafka's own Raft-based controller, and Kafka 4.0 removed ZooKeeper mode. A new cluster needs no separate ZooKeeper ensemble, so a beginner setup has one fewer system to run.\"},\"name\":\"Does Kafka still need ZooKeeper?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"You can run both, and each broker keeps its own job. A service might send task messages to RabbitMQ and write events to a Kafka topic. That means two systems to monitor and upgrade, so add the second broker only when a target needs it.\"},\"name\":\"Can I run both brokers in one system?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"RabbitMQ supports more than AMQP. Its documentation says it supports several messaging protocols, directly and through plugins, including MQTT and STOMP. Which protocols a given install accepts depends on the plugins you enable, so two installs of RabbitMQ can accept different protocols.\"},\"name\":\"Is RabbitMQ limited to AMQP?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"It depends on the job and your setup. For a plain task queue, RabbitMQ usually has less to configure, because there is one queue and no log layout to plan. For event history with several readers, Kafka's extra operating work buys the retained log.\"},\"name\":\"Which is easier for a first project to operate?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q379626\",\"@type\":\"Thing\",\"description\":\"computer network protocol\",\"name\":\"Advanced Message Queuing Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Advanced_Message_Queuing_Protocol\",\"https://www.wikidata.org/wiki/Q379626\",\"https://www.google.com/search?kgmid=/m/0dyn96\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q10322548\",\"@type\":\"Thing\",\"description\":\"publish-subscribe based messaging protocol\",\"name\":\"MQTT\",\"sameAs\":[\"https://en.wikipedia.org/wiki/MQTT\",\"https://www.wikidata.org/wiki/Q10322548\",\"https://www.google.com/search?kgmid=/m/0h5619c\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q3500209\",\"@type\":\"Thing\",\"description\":\"communications protocol\",\"name\":\"Streaming Text Oriented Messaging Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Streaming_Text_Oriented_Messaging_Protocol\",\"https://www.wikidata.org/wiki/Q3500209\",\"https://www.google.com/search?kgmid=/m/0281q22\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q28865\",\"@type\":\"Thing\",\"description\":\"general-purpose programming language\",\"name\":\"Python\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Python_(programming_language)\",\"https://www.wikidata.org/wiki/Q28865\",\"https://www.google.com/search?kgmid=/m/05z1_\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1071360\",\"@type\":\"Thing\",\"description\":\"messaging pattern in software design where publishers send messages in categories that subscribers listen to\",\"name\":\"Publish–subscribe pattern\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Publish%E2%80%93subscribe_pattern\",\"https://www.wikidata.org/wiki/Q1071360\",\"https://www.google.com/search?kgmid=/m/04tr29\"]}],\"name\":\"Should beginners pick kafka or RabbitMQ first?\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/FXfdEqVOMNu3UDuOmUFgLoElvVOA4y1D.webp\"},\"url\":\"https://cogore.com/blog/kafka-rabbitmq-beginners\"},{\"@id\":\"https://cogore.com/blog/kafka-rabbitmq-beginners#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q2081413\"},{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"RabbitMQ vs. Apache Kafka®\",\"url\":\"https://www.rabbitmq.com/docs/compare/kafka\"},{\"@type\":\"CreativeWork\",\"name\":\"RabbitMQ Streams\",\"url\":\"https://www.rabbitmq.com/docs/streams\"},{\"@type\":\"CreativeWork\",\"name\":\"RabbitMQ tutorial: Work Queues\",\"url\":\"https://www.rabbitmq.com/tutorials/tutorial-two-python\"},{\"@type\":\"CreativeWork\",\"name\":\"RabbitMQ tutorial: Publish/Subscribe\",\"url\":\"https://www.rabbitmq.com/tutorials/tutorial-three-python\"},{\"@type\":\"CreativeWork\",\"name\":\"RabbitMQ tutorial: Topics\",\"url\":\"https://www.rabbitmq.com/tutorials/tutorial-five-python\"},{\"@type\":\"CreativeWork\",\"name\":\"KIP-932: Queues for Kafka\",\"url\":\"https://cwiki.apache.org/confluence/display/KAFKA/KIP-932%3A+Queues+for+Kafka\"},{\"@type\":\"CreativeWork\",\"name\":\"Protocols | RabbitMQ\",\"url\":\"https://www.rabbitmq.com/docs/protocols\"},{\"@type\":\"CreativeWork\",\"name\":\"RabbitMQ Consumers\",\"url\":\"https://www.rabbitmq.com/docs/consumers\"},{\"@type\":\"CreativeWork\",\"name\":\"Consumer Acknowledgements and Publisher Confirms | RabbitMQ\",\"url\":\"https://www.rabbitmq.com/docs/confirms\"},{\"@type\":\"CreativeWork\",\"name\":\"Quorum Queues | RabbitMQ\",\"url\":\"https://www.rabbitmq.com/docs/quorum-queues\"}],\"dateModified\":\"2026-12-19\",\"datePublished\":\"2026-12-19\",\"description\":\"Kafka vs RabbitMQ for beginners? Pick RabbitMQ for task queues and flexible routing, Kafka for replay by several readers. Compare them with real backlog math.\",\"headline\":\"Should beginners pick kafka or RabbitMQ first?\",\"image\":\"https://api.birchseek.com/m/FXfdEqVOMNu3UDuOmUFgLoElvVOA4y1D.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/kafka-rabbitmq-beginners#webpage\"},\"keywords\":[\"kafka vs rabbitmq for beginners\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/kafka-rabbitmq-beginners#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q379626\"},{\"@id\":\"https://www.wikidata.org/wiki/Q10322548\"},{\"@id\":\"https://www.wikidata.org/wiki/Q3500209\"},{\"@id\":\"https://www.wikidata.org/wiki/Q28865\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1071360\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2279},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"rate-seeking algorithm\",\"name\":\"Exponential backoff\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Exponential_backoff\",\"https://www.wikidata.org/wiki/Q1417920\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"clock deviation from perfect periodicity\",\"name\":\"Jitter\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Jitter\",\"https://www.wikidata.org/wiki/Q1052698\",\"https://www.google.com/search?kgmid=/m/0bb8g\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - kafka
  - rabbitmq
  - message queues
  - event streaming
  - consumer groups
  - idempotency
title: Should beginners pick kafka or RabbitMQ first?
---

**Kafka vs RabbitMQ for beginners comes down to work distribution versus event history: start with RabbitMQ for task queues and flexible routing, and Kafka for a replayable history that several independent readers consume. Treat that as a heuristic, since [the two systems keep growing](https://www.rabbitmq.com/docs/compare/kafka) toward each other. For a few thousand tasks per day, the cheaper design that meets your targets wins.**

One service must hand work or events to another, and two broker names keep coming up: Kafka and RabbitMQ. You don't need to have run either one.

After reading, you can state each system's model in two sentences, work out how fast a backlog grows, and pick a first broker before you write the first producer.

> **Key Takeaways**
> - At 1,000 msg/s in and 600 msg/s out, the backlog grows 400 msg/s on either broker.
> - [Kafka group parallelism](https://www.rabbitmq.com/docs/compare/kafka) stops at the partition count: 3 partitions, 3 useful consumers.
> - Replay after acknowledgment needs a log, a Kafka topic or a [RabbitMQ stream](https://www.rabbitmq.com/docs/streams), not a classic or quorum queue.
> - [RabbitMQ requeues unacknowledged messages](https://www.rabbitmq.com/tutorials/tutorial-two-python) when a consumer dies, so consumers must be idempotent.

## Kafka vs RabbitMQ for beginners: how does each one work?

RabbitMQ routes each message through an exchange to a queue and, for classic and quorum queues, deletes it once a consumer acknowledges it, as the [RabbitMQ Work Queues tutorial](https://www.rabbitmq.com/tutorials/tutorial-two-python) shows.

![Illustration for Kafka vs RabbitMQ for beginners: how does each one work?](/blog/kafka-rabbitmq-beginners/image-1-bd86804e0910.webp)

| Concept | RabbitMQ | Kafka |
| --- | --- | --- |
| Where a message goes | Exchange, then bound queue | Partition of a topic |
| After a consumer reads it | Removed after acknowledgment | Kept until retention expires |
| Who tracks progress | Broker, per message | Each consumer group, by offset |
| Parallel readers | Consumers share one queue | One consumer per partition in a group |

In RabbitMQ, a producer publishes to an **exchange**, and the exchange applies its rules to pick queues. [RabbitMQ's Publish/Subscribe tutorial](https://www.rabbitmq.com/tutorials/tutorial-three-python) says "A binding is a relationship between an exchange and a queue."

A **queue** holds messages until a consumer takes them. An **acknowledgment** is the consumer's signal that it finished the message, so the broker may delete it.

In Kafka, a **topic** is a named log of records, split into **partitions**. An **offset** is a record's position inside one partition.

A **consumer group** is a set of consumers that share a topic, and each group keeps its own offsets.

That's why two groups can read the same topic at different speeds.

### One example: order events

In a RabbitMQ topic exchange, a queue bound with the pattern `orders.#` receives `orders.created` and `orders.cancelled`. In the [RabbitMQ Topics tutorial](https://www.rabbitmq.com/tutorials/tutorial-five-python), `#` "can substitute for zero or more words." A second queue bound only to `orders.cancelled` gets the cancellations alone.

In Kafka, take a topic named `orders` with 3 partitions. The same two event types sit in the log as records.

A billing group and an analytics group each read all 3 partitions and keep their own offsets. Each group can run at most 3 busy consumers, one per partition.

## Do streams and share groups end the old queue versus log split?

No: streams and share groups give each broker a feature from the other side, but neither changes its default behavior.

RabbitMQ added streams in 3.9. [RabbitMQ's streams documentation](https://www.rabbitmq.com/docs/compare/kafka) says: "Streams model an append-only log of messages that can be repeatedly read until they expire."

Reads don't remove anything from a stream, and retention decides when old data goes. If a consumer needs to replay yesterday's messages after acknowledging them, a stream can serve that.

Super streams came in 3.11. A super stream is "a logical stream made of individual, regular streams", which splits the data into partitions. With single active consumer, one consumer at a time reads each partition, which keeps order within it.

Classic and quorum queues still delete a message after the consumer acknowledges it. Replay still means you chose a stream.

On the Kafka side, [KIP-932 ("Queues for Kafka")](https://cwiki.apache.org/confluence/display/KAFKA/KIP-932%3A+Queues+for+Kafka) adds share groups. Consumers in a share group acquire and acknowledge individual messages, and a group can hold more consumers than the topic has partitions.

A default consumer group still caps parallelism at the partition count.

"Kafka for streaming, RabbitMQ for queues" gets you to a first pick. [The RabbitMQ team itself writes](https://www.rabbitmq.com/docs/compare/kafka) that the two systems "started from opposite ends of the problem and have been growing towards each other for years."

Check your own needs (replay, per-message acknowledgment, protocols) against what each feature changes.

## How does message order hold up when you add consumers?

Message order holds inside one Kafka partition and inside one RabbitMQ queue with one consumer, and adding consumers changes what each system can promise.

In Kafka, the record key picks the partition.

Orders for customer 42 stay in sequence. Orders for customer 42 and customer 43 may land in different partitions, so no order holds between them.

Parallelism comes from partitions. With 3 partitions, at most 3 consumers in the group do work, and a 4th sits idle.

RabbitMQ delivers a queue's messages in order, but order can break once several consumers share it. Consumer A takes message 1 and consumer B takes message 2. B can finish first.

A priority queue can also deliver a higher-priority message ahead of older ones.

The [RabbitMQ consumers documentation](https://www.rabbitmq.com/docs/consumers) describes a fix: "Consuming with only one consumer is useful when messages must be consumed and processed in the same order they arrive in the queue." That's the single active consumer option, and a standby consumer takes over if the active one dies.

To keep order as you add consumers:

- In Kafka, set a key on each record and pick a partition count that matches the consumers you want.
- In RabbitMQ, use one consumer, or enable single active consumer, when per-queue order matters.

## What happens when the producer outpaces the consumer?

A producer that outpaces its consumer builds a backlog equal to the gap between the two rates, and neither broker changes that arithmetic. Say a producer sends 1,000 msg/s and a single consumer handles 600 msg/s.

```text
growth     = 1,000 - 600 = 400 msg/s
per minute = 400 x 60    = 24,000 msg
per hour   = 400 x 3,600 = 1,440,000 msg
```

In RabbitMQ, the queue depth rises by 400 msg/s. Consumer prefetch limits how many unacknowledged messages one consumer holds at a time, so the rest wait in the queue.

In Kafka, the log keeps every record, and the group's consumer lag (log end offset minus committed offset) rises by 400 per second.

If lag outgrows retention, records are deleted before anyone reads them.

What you add depends on the gap:

- A second consumer brings capacity to 1,200 msg/s against 1,000 msg/s, and the backlog drains at 200 msg/s. An hour of backlog (1,440,000 msg) takes 7,200 s, or 2 hours, to clear. In Kafka this only works if the topic has at least 2 partitions.
- Idempotent handlers make redelivery safe, since after a crash the same message can arrive twice.
- Load shedding and backpressure apply when capacity can't grow: the producer drops low-value work or slows down when the queue fills.

A broker choice doesn't close a capacity gap. You can't fix a rate problem by renaming the pipe. The [concept pages on queues, backpressure and idempotency](https://cogore.com/learn) show each effect on a board. In the Queue world on the [level map](https://cogore.com/map), you can break a queue design and watch it recover.

## What does an acknowledgment guarantee when something crashes?

An acknowledgment guarantees only what the receiver had done when it answered, so a crash can still make a message run twice. A consumer holds 50 messages and crashes before it acknowledges them.

A Kafka consumer that dies before committing leaves its replacement in the group to start at the last committed offset, so it re-reads those records. In both systems the work done before the crash runs again.

Consumers must be [idempotent](https://cogore.com/learn/idempotency): handling a message twice leaves the same result as handling it once.

Producer durability is a separate question. A consumer's acknowledgment says the work is done, but it doesn't say the producer's message was stored safely.

For Kafka producers, the documentation describes acks=all as: "This means the leader will wait for the full set of in-sync replicas to acknowledge the record."

For RabbitMQ producers, publisher confirms answer that question. The documentation says "the basic.ack is sent when a message has been accepted by all the queues".

[Quorum queues](https://www.rabbitmq.com/docs/quorum-queues) are "based on the Raft consensus algorithm", so acceptance by one follows its replication rule, and waiting for more copies takes longer.

## Kafka vs RabbitMQ for beginners: which should you pick first?

A beginner should pick from the need: RabbitMQ when each message goes to one worker, Kafka when many readers each keep their own offset.

| Need | First choice | What picking it costs |
| --- | --- | --- |
| Task queue | RabbitMQ | No replay after ack on a classic queue |
| Fan-out to several readers | Kafka | Operating a partitioned log |
| Replay | Kafka | Retention storage and offset handling |
| Complex routing | RabbitMQ | Exchanges and bindings to design |
| Multiple protocols | RabbitMQ | No retained log by default |
| Ordering per key | Kafka | Sizing partitions up front |

For ordering per key, the cost is the partition count. A count that is too low caps your parallelism, so you size it before the first producer writes.

Streams and share groups change two rows. A RabbitMQ stream gives replay and fan-out without leaving RabbitMQ.

A Kafka share group gives queue-style delivery without leaving Kafka, though you still run the log.

Throughput and latency on either broker depend on message size, replication, the acks setting and hardware. Measure your own message size and durability settings before you trust any rate someone quotes.

A few thousand tasks per day rarely needs a log: a queue and a few workers meet that target at lower operating cost. To watch a queue fall behind and recover, open the Queue world on the [level map](https://cogore.com/map).

The short answer to kafka vs rabbitmq for beginners:

- RabbitMQ: task queues, flexible routing and mixed protocols, when you don't need to re-read old messages.
- Kafka: replay, several independent readers and per-key ordering, when you accept running a partitioned log.

## Kafka vs RabbitMQ for beginners: which mistakes make a broker cost more than the job?

Four mistakes make either broker cost more than the job, and each has a short fix.

1. Kafka for a small task load. A few thousand tasks per day is a trickle: 5,000 tasks/day ÷ 86,400 s = 0.06 msg/s. You'd run a partitioned, replicated log for a rate one queue absorbs. Fix: choose by need (replay, fan-out, routing), and start a plain task queue on RabbitMQ.

2. Expecting replay from a classic or quorum queue. Once a consumer acknowledges a message, the queue doesn't keep it for a second read, so a bug found an hour later can't be reprocessed. Fix: publish to a [RabbitMQ stream](https://www.rabbitmq.com/docs/streams), which readers can re-read until its messages expire.

3. More consumers than partitions in a Kafka group. With 3 partitions and 5 consumers, 2 consumers sit idle. Fix: add partitions, or use share groups if per-message distribution is the goal.

4. Skipping idempotency. A consumer that crashes before acknowledging gets the message again, so a charge or an email can run twice. Fix: store each message ID and skip IDs you've already handled.

To see all four fail, build the queue in the [Cogore sandbox](https://cogore.com/sandbox) and break it on purpose.

## Kafka vs RabbitMQ for beginners: frequently asked questions

### Can I run both brokers in one system?

Yes, and each broker keeps its own job: a service can send task messages to RabbitMQ and write events to a Kafka topic. That means two systems to monitor and upgrade, so add the second broker only when a target needs it.

### Is RabbitMQ limited to AMQP?

No: [RabbitMQ's protocols documentation](https://www.rabbitmq.com/docs/protocols) says: "RabbitMQ supports several messaging protocols, directly and through the use of plugins." These include AMQP 1.0, MQTT, STOMP and the stream protocol, and a stream can receive messages that other protocols publish through bindings. Which protocols a given install accepts depends on the plugins you enable.

### Which is easier for a first project to operate?

For a plain task queue, RabbitMQ usually has less to configure, because there is one queue and no log layout to plan. For event history with several readers, Kafka's extra operating work buys the retained log.

## Break a queue design on a board before you pick a broker

Before you settle kafka vs rabbitmq for beginners, write down three numbers: your peak load in msg/s, what your consumers can handle in msg/s, and what one more consumer costs per month. Then answer one question: does anyone need to read old messages again, or is the job only to hand out tasks?

If consumer capacity covers the load and nobody replays, pick the cheaper design that meets it. If the load is higher, the backlog grows by the difference every second, and you'll need more consumers, more partitions or load shedding.

Test that arithmetic on a board. Play [level 1 in the Signal world](https://cogore.com/play/signal-01) and watch what a fixed capacity does to a design. Then open the [level map](https://cogore.com/map), go to the Queue world, and break a queue design to watch it recover.

## Sources

[RabbitMQ vs. Apache Kafka®](https://www.rabbitmq.com/docs/compare/kafka) · [RabbitMQ Streams](https://www.rabbitmq.com/docs/streams) · [RabbitMQ tutorial: Work Queues](https://www.rabbitmq.com/tutorials/tutorial-two-python) · [RabbitMQ tutorial: Publish/Subscribe](https://www.rabbitmq.com/tutorials/tutorial-three-python) · [RabbitMQ tutorial: Topics](https://www.rabbitmq.com/tutorials/tutorial-five-python) · [KIP-932: Queues for Kafka](https://cwiki.apache.org/confluence/display/KAFKA/KIP-932%3A+Queues+for+Kafka) · [Consumer Acknowledgements and Publisher Confirms | RabbitMQ](https://www.rabbitmq.com/docs/confirms) · [Protocols | RabbitMQ](https://www.rabbitmq.com/docs/protocols). Every other source is linked where the article cites it.

Facts checked on 16 December 2026 against 10 sources.
