---
description: Queue or log for your service? In queues vs logs, a queue deletes a message once acknowledged and a log keeps it. Get the math for idle consumers and backlog.
faq:
  - answer: A queue deletes a message once a consumer acknowledges it, so it tracks work left to do. A log keeps messages for a retention period and each consumer tracks its own offset, so it tracks history. Choose a queue for jobs that run once, and a log when several readers need the same facts or replay.
    question: What is the difference between a queue and a log?
  - answer: SQS keeps an unprocessed message for 4 days by default. You can set retention anywhere from 60 seconds up to 14 days, which is 1,209,600 seconds. A queue deletes a message once a consumer acknowledges it, so retention only matters for messages that are still waiting.
    question: How long does SQS keep a message that nobody processes?
  - answer: "Kafka offers exactly-once delivery for Kafka-to-Kafka processing, which it reaches with transactions. Kafka documents exactly-once as delivering each message once and only once. Writing to an external system needs the consumer's position coordinated with the stored output, since the result lives outside Kafka."
    question: Does Kafka offer exactly-once delivery?
  - answer: You can add partitions to a Kafka topic later, but existing data stays where it is. A key hashed as hash(key) % number_of_partitions can map to a different partition after the partition count changes, which can disturb consumers that rely on per-key order.
    question: Can you add partitions to a Kafka topic later?
publishDate: "2026-12-25"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/queues-vs-logs#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\",\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2081413\",\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-25\",\"description\":\"Queue or log for your service? In queues vs logs, a queue deletes a message once acknowledged and a log keeps it. Get the math for idle consumers and backlog.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A queue deletes a message once a consumer acknowledges it, so it tracks work left to do. A log keeps messages for a retention period and each consumer tracks its own offset, so it tracks history. Choose a queue for jobs that run once, and a log when several readers need the same facts or replay.\"},\"name\":\"What is the difference between a queue and a log?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"SQS keeps an unprocessed message for 4 days by default. You can set retention anywhere from 60 seconds up to 14 days, which is 1,209,600 seconds. A queue deletes a message once a consumer acknowledges it, so retention only matters for messages that are still waiting.\"},\"name\":\"How long does SQS keep a message that nobody processes?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Kafka offers exactly-once delivery for Kafka-to-Kafka processing, which it reaches with transactions. Kafka documents exactly-once as delivering each message once and only once. Writing to an external system needs the consumer's position coordinated with the stored output, since the result lives outside Kafka.\"},\"name\":\"Does Kafka offer exactly-once delivery?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"You can add partitions to a Kafka topic later, but existing data stays where it is. A key hashed as hash(key) % number_of_partitions can map to a different partition after the partition count changes, which can disturb consumers that rely on per-key order.\"},\"name\":\"Can you add partitions to a Kafka topic later?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q4033880\",\"@type\":\"Thing\",\"description\":\"service offered by Amazon Web Services\",\"name\":\"Amazon Simple Queue Service\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_Simple_Queue_Service\",\"https://www.wikidata.org/wiki/Q4033880\",\"https://www.google.com/search?kgmid=/m/02rsnml\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q22908871\",\"@type\":\"Thing\",\"description\":\"cloud-based service\",\"name\":\"Amazon Simple Notification Service\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_Simple_Notification_Service\",\"https://www.wikidata.org/wiki/Q22908871\",\"https://www.google.com/search?kgmid=/g/11clw70lbd\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q5689070\",\"@type\":\"Thing\",\"description\":\"performance-limiting phenomenon in computer networking\",\"name\":\"Head-of-line blocking\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Head-of-line_blocking\",\"https://www.wikidata.org/wiki/Q5689070\",\"https://www.google.com/search?kgmid=/m/0c_p4d\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q848010\",\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q456157\",\"@type\":\"Organization\",\"description\":\"subsidiary of Amazon that provides on-demand cloud computing platforms on a metered pay-as-you-go basis\",\"name\":\"Amazon Web Services\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_Web_Services\",\"https://www.wikidata.org/wiki/Q456157\",\"https://www.google.com/search?kgmid=/m/05nrgx\"]}],\"name\":\"Queues vs logs: How to choose a message broker\",\"url\":\"https://cogore.com/blog/queues-vs-logs\"},{\"@id\":\"https://cogore.com/blog/queues-vs-logs#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2081413\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Using dead-letter queues in Amazon SQS - Amazon Simple Queue Service\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-dead-letter-queues.html\"},{\"@type\":\"CreativeWork\",\"name\":\"RabbitMQ Streams\",\"url\":\"https://www.rabbitmq.com/docs/streams\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon SQS message quotas, Amazon SQS Developer Guide\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/quotas-messages.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Cogore: learn system design by playing\",\"url\":\"https://cogore.com/\"},{\"@type\":\"CreativeWork\",\"name\":\"System design level map\",\"url\":\"https://cogore.com/map\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-25\",\"description\":\"Queue or log for your service? In queues vs logs, a queue deletes a message once acknowledged and a log keeps it. Get the math for idle consumers and backlog.\",\"headline\":\"Queues vs logs: How to choose a message broker\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/queues-vs-logs#webpage\"},\"keywords\":[\"queues vs logs\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/queues-vs-logs#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q4033880\"},{\"@id\":\"https://www.wikidata.org/wiki/Q22908871\"},{\"@id\":\"https://www.wikidata.org/wiki/Q5689070\"},{\"@id\":\"https://www.wikidata.org/wiki/Q848010\"},{\"@id\":\"https://www.wikidata.org/wiki/Q456157\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2125},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - message queues
  - event logs
  - kafka
  - sqs
  - idempotency
  - system design
title: "Queues vs logs: How to choose a message broker"
updatedDate: "2026-12-27"
---

**In queues vs logs, the deciding question is what happens to a message after it's read: a queue deletes it once a consumer acknowledges it, and a log keeps it for a set time, read or not. Pick a queue for work left to do, such as jobs. Pick a log for history to keep, such as events you may replay.**

You have to pick a broker for a new service, and most advice on queues vs logs stops at "Kafka is a log, SQS is a queue." That label won't tell you whether a design meets its targets for replay, latency, parallelism and cost.

With the arithmetic here you can work out idle consumers, backlog growth and duplicate risk for either model, then pick the cheapest design that passes. Mixed designs count too: a log for shared facts with a queue per team for jobs, or a database table at modest volume.

> **Key Takeaways**
> - A queue scales with consumer count. A log caps parallelism at partition count: 10 consumers on 4 partitions leaves 6 idle.
> - Both models redeliver after a failure, so make consumers idempotent: a retried charge must not bill twice.
> - Backlog grows by arrival rate minus drain rate: 500 msg/s in and 400 msg/s out adds 6,000 messages per minute.

## Queues vs logs: what happens to a message after it is read?

After a read, a queue removes the message and a log keeps it, and that one difference decides replay, fan-out and failure handling.

| Question after a read | Queue (SQS, RabbitMQ queues) | Log (Kafka topic) |
| --- | --- | --- |
| What happens to the message | Deleted on acknowledgment | Kept for a set time |
| Replay | No, the message is gone | Yes, from an earlier offset |
| Fan-out to teams | One queue per team | Many groups read one topic |
| Ordering and parallelism | Add consumers; FIFO groups keep order | Order per partition |
| Failure | Redelivered if not acknowledged | Re-read from the stored offset |
| State the broker tracks | Work left to do | History, plus an offset per consumer |

An offset is a reader's position in the log, kept per consumer group.

A queue is the other model. In a queue, one consumer processes a message and acknowledges it, and only then is it deleted. If the consumer doesn't acknowledge in time (SQS's visibility timeout), the message goes to another consumer.

Consider an order event that billing, email and analytics all need. [Amazon SNS](https://docs.aws.amazon.com/sns/latest/dg/sns-common-scenarios.html) can replicate one published message to multiple endpoints, including SQS queues, so each team gets its own queue and deletes only its own copies. A Kafka topic holds a single copy, and each team's consumer group reads it at its own offset.

A queue wins when the message is a job: send this email, resize this image. Adding consumers speeds up the drain, and an empty queue means the work is done.

A log wins when history matters: a new team must read last week's events, or a bug fix needs a replay. Replay has a price. Order and parallelism are tied to partitions.

Use a queue for jobs where each message needs one successful handler. Use a log for shared facts that several teams read, or must read again.

Typical fits for each side:

- **Queue**: send an email, resize an image, call a webhook, render one invoice.
- **Log**: order placed, payment failed, stock changed, or any fact a new team may need to replay.
- **Both**: a log for the fact, plus a queue of jobs per team that acts on it.

## Queues vs logs: how many consumers can you run before some sit idle?

A queue with competing consumers puts every extra worker to use, while a log stops using workers once they outnumber partitions.

Queue docs describe the opposite: you add consumers to process faster.

Take a 4-partition topic, a group of 10 consumers and 300 msg/s arriving:

```text
Assumptions (illustrative rates, not measured)
  1 worker drains 50 msg/s
  Log topic: 4 partitions, consumer group: 10 consumers

Active consumers = min(10, 4)  = 4
Idle consumers   = 10 - 4      = 6
Group cap        = 4 x 50      = 200 msg/s

Arrival rate     = 300 msg/s
Log backlog      = 300 - 200   = 100 msg/s growth
After 60 s       = 100 x 60    = 6,000 messages waiting

Queue, 6 workers = 6 x 50      = 300 msg/s, backlog growth 0
```

The log misses a latency target here. Most of the group sits idle. The queue meets it with 6 workers, and none sit idle.

Raising the log to 6 partitions lifts the cap to 300 msg/s, at the price of order. That trade is real.

More partitions mean more parallel consumers and fewer records that share one order. Cogore's concept page on [partitioning](https://cogore.com/learn) covers that trade.

SQS FIFO queues have the same limit. They keep ordering per group, so the number of message groups bounds parallelism the way partitions do.

## What happens to a poison message or a duplicate delivery?

A queue retries a poison message and then parks it in a dead-letter queue, a log stalls the partition behind it, and both models deliver duplicates whenever a consumer fails before it confirms.

In a queue, the broker redelivers a poison message, and after a set number of failed receives it moves the message to a dead-letter queue. The [Amazon SQS Developer Guide](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-dead-letter-queues.html) says SQS "supports dead-letter queues, which other queues (source queues) can target for messages that can't be processed (consumed) successfully."

In a log, a consumer that fails on a record and doesn't commit reads the same record again, and the partition stalls. If it commits past the record, the consumer never sees it again, so write the record to a parking topic first.

The stall costs more in a log because of [head-of-line blocking](https://cogore.com/learn/head-of-line-blocking). In a queue, one stuck message holds one worker. In a log, it holds every record behind it in the partition.

Suppose a partition receives 50 msg/s, and a poison record is retried every 30 s for 10 min. That is 50 × 600 = 30,000 messages waiting. In a queue with 10 workers, the same message costs 1 worker, or 10% of capacity.

Duplicates in a queue come from missed acknowledgments. SQS hides a received message for the visibility timeout and hands it to another consumer if no acknowledgment arrives. [RabbitMQ's documentation](https://www.rabbitmq.com/docs/confirms) says "any delivery (message) that was not acked is automatically requeued when the channel (or connection) on which the delivery happened is closed."

In a log, a consumer that processes first and commits after gets at-least-once delivery.

Suppose a charge call takes 45 s and your visibility timeout is 30 s. The message reappears at second 30, a second worker receives it, and the card is charged twice.

The fix is an [idempotency](https://cogore.com/learn/idempotency) key on the charge, for example the order ID. Check the key before the side effect, and skip the charge if the key is already recorded.

## How do you watch backlog in queues vs logs before it hurts?

Backlog, the number of messages that have arrived and are not yet finished, is the one metric that warns you in both models. Growth per minute is (arrival rate minus drain rate) x 60.

Say 400 msg/s arrive and the workers drain 300 msg/s:

```text
growth = (400 - 300) msg/s x 60 s = 6,000 msg per minute
backlog after 60 s = 6,000 msg
```

A queue's state is the work that is left, so this backlog is the queue filling up.

If you set a length limit of 100,000 messages (an assumed figure), the queue is full in 100,000 / 100 msg/s = 1,000 s, about 17 minutes. After that the broker rejects new messages or drops old ones, so look up your broker's overflow setting before you need it.

In queues vs logs alike, track these numbers for each consumer:

- Arrival rate, in msg/s.
- Drain rate, in msg/s.
- Backlog or consumer lag, in messages.
- Growth per minute, so an alert fires before the length limit or the retention window is hit.

A log calls the same gap consumer lag. A log keeps records for a set time, read or not, so a consumer that falls behind by more than the retention window loses unread data.

Both cases call for [backpressure](https://cogore.com/learn/backpressure), the signal that tells a producer to slow down. The Queue world on the [level map](https://cogore.com/map) puts this kind of backlog on a board.

## Queue or log: how do you choose when brokers now overlap?

Pick by the unit of state: a queue tracks work left to do and a log tracks history to keep, even when one broker offers both.

RabbitMQ now offers both models. [RabbitMQ's streams documentation](https://www.rabbitmq.com/docs/streams) says streams "model an append-only log of messages that can be repeatedly read until they expire." Use a stream when several readers need the same history, and keep a classic queue for jobs.

A log for shared facts and a queue per team for jobs combine the two. An "order placed" event lives on the log for every team to read. Billing then turns it into its own queue of "send invoice" jobs, with its own workers, retries and dead-letter queue.

In that design, a failing job in billing never stalls a partition that search also reads. Each team owns its own failures.

A database table can act as a queue at modest volume. One row per job with a status column works when you already run the database, and workers claim a row by updating its status inside one transaction.

The table adds no new part to run. That is its appeal. It stops being cheap once polling competes with your normal queries.

Signs you have outgrown the table:

- Polling queries show up among your slowest queries.
- Workers wait on locked rows instead of doing work.
- You need fan-out or replay, which a table of jobs does not give you.

When two designs both fit, targets decide. Say 60 jobs/s arrive, and each job takes 100 ms, so one worker finishes 10 jobs/s. A log with 2 partitions drains at most 20 jobs/s, so the backlog grows by (60 - 20) x 60 = 2,400 jobs per minute.

A queue with 8 workers drains 80 jobs/s and stays near zero. Only the log can replay last week's events. Choose the cheapest design that passes every target.

You can try the queue side in the Queue world of the [level map](https://cogore.com/map).

## Frequently asked questions

### What is the difference between a queue and a log?

A queue deletes a message once a consumer acknowledges it, so it tracks work left to do. A log keeps messages for a retention period and each consumer tracks its own offset, so it tracks history. Choose a queue for jobs that run once, and a log when several readers need the same facts or replay.

### How long does SQS keep a message that nobody processes?

[SQS keeps it for 4 days by default](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/quotas-messages.html). You can set retention from 60 seconds up to 14 days (1,209,600 seconds).

### Does Kafka offer exactly-once delivery?

Do not count on it end to end. Writing to an external system needs the consumer's position coordinated with the stored output, so the safer path is an idempotent consumer that ignores a repeated message.

### Can you add partitions to a Kafka topic later?

A key hashed as hash(key) % number_of_partitions can map to a different partition afterward, which can disturb consumers that rely on per-key order. Plan the partition count before keyed consumers depend on it.

## Test your queue or log choice on a live board

Before you pick, write down the targets and limits the service must meet:

- **Replay**: does any reader need old messages again?
- **p99 latency**: how long may a message wait before it is handled?
- **Consumer count**: how many workers must run in parallel?
- **Monthly cost**: what is the budget for the broker and its workers?

Then work the arithmetic for both models against these targets, as in the consumer and backlog examples.

To try queues vs logs on a live board, start with [level 1 on Cogore](https://cogore.com/play/signal-01). Then open the [level map](https://cogore.com/map), find the Queue world and play a queue level.

[Cogore](https://cogore.com/) is free. Its parts don't claim to match any one broker's behavior, so read your broker's documentation for its exact limits.

## Sources

[Using dead-letter queues in Amazon SQS - Amazon Simple…](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-dead-letter-queues.html) · [RabbitMQ Streams](https://www.rabbitmq.com/docs/streams) · [Amazon SQS message quotas, Amazon SQS Developer Guide](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/quotas-messages.html) · [System design level map](https://cogore.com/map) · [Cogore: learn system design by playing](https://cogore.com/)

Facts checked on 22 December 2026 against 5 sources.
