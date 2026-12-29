---
description: "At least once vs exactly once delivery: networks can't deliver exactly once, so pair at-least-once delivery with an idempotent consumer. Learn the pattern."
faq:
  - answer: Delivery semantics count how many times a broker hands a message to a consumer. Processing semantics count how many times its effect lands in the system. A broker can deliver twice and still produce one effect if the consumer is idempotent.
    question: What is the difference between delivery semantics and processing semantics?
  - answer: Redis SET NX works as a fast pre-check, but it cannot be the final dedup record because a Redis write and a database write are two systems. A crash between them reopens the duplicate window, so the database must hold the final unique constraint, in the same transaction as the business write.
    question: Can I use Redis SET NX for the dedup record?
  - answer: "Webhook receivers must handle duplicates, because senders retry on timeouts. Stripe's documentation says webhook endpoints \"might occasionally receive the same event more than once\". The receiver should store each event ID it processes and skip any repeat that arrives with an ID already stored."
    question: Do webhook receivers need to handle duplicates?
image: /blog/exactly-once-delivery/featured-4a46ac24a89b.webp
image_alt: "Illustration for At least once vs exactly once delivery: How to pick"
publishDate: "2026-12-08"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/exactly-once-delivery#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q368988\",\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1182260\",\"@type\":\"Thing\",\"description\":\"data processing technique to eliminate duplicate copies of repeating data\",\"name\":\"Data deduplication\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Data_deduplication\",\"https://www.wikidata.org/wiki/Q1182260\",\"https://www.google.com/search?kgmid=/m/043n6w3\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2553302\",\"@type\":\"Thing\",\"description\":\"mechanism for event-driven callbacks used in web development\",\"name\":\"Webhook\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Webhook\",\"https://www.wikidata.org/wiki/Q2553302\",\"https://www.google.com/search?kgmid=/m/0ll4cbr\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-08\",\"description\":\"At least once vs exactly once delivery: networks can't deliver exactly once, so pair at-least-once delivery with an idempotent consumer. Learn the pattern.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Delivery semantics count how many times a broker hands a message to a consumer. Processing semantics count how many times its effect lands in the system. A broker can deliver twice and still produce one effect if the consumer is idempotent.\"},\"name\":\"What is the difference between delivery semantics and processing semantics?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Redis SET NX works as a fast pre-check, but it cannot be the final dedup record because a Redis write and a database write are two systems. A crash between them reopens the duplicate window, so the database must hold the final unique constraint, in the same transaction as the business write.\"},\"name\":\"Can I use Redis SET NX for the dedup record?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Webhook receivers must handle duplicates, because senders retry on timeouts. Stripe's documentation says webhook endpoints \\\"might occasionally receive the same event more than once\\\". The receiver should store each event ID it processes and skip any repeat that arrives with an ID already stored.\"},\"name\":\"Do webhook receivers need to handle duplicates?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q848010\",\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\",\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\",\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2081413\",\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\",\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q4033880\",\"@type\":\"Thing\",\"description\":\"service offered by Amazon Web Services\",\"name\":\"Amazon Simple Queue Service\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_Simple_Queue_Service\",\"https://www.wikidata.org/wiki/Q4033880\",\"https://www.google.com/search?kgmid=/m/02rsnml\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q9158\",\"@type\":\"Thing\",\"description\":\"electronic changing digital messages between a network\",\"name\":\"Email\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Email\",\"https://www.wikidata.org/wiki/Q9158\",\"https://www.google.com/search?kgmid=/m/02nf_\"]}],\"name\":\"At least once vs exactly once delivery: How to pick\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/F8ZMqfCdWemMOxliz2XSjBzXXrRi4F2e.webp\"},\"url\":\"https://cogore.com/blog/exactly-once-delivery\"},{\"@id\":\"https://cogore.com/blog/exactly-once-delivery#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q368988\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1182260\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2553302\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Impossibility of Distributed Consensus with One Faulty Process\",\"url\":\"https://groups.csail.mit.edu/tds/papers/Lynch/jacm85.pdf\"},{\"@type\":\"CreativeWork\",\"name\":\"Consumer Acknowledgements and Publisher Confirms | RabbitMQ\",\"url\":\"https://www.rabbitmq.com/docs/confirms\"},{\"@type\":\"CreativeWork\",\"name\":\"Stripe API Reference: Idempotent requests\",\"url\":\"https://docs.stripe.com/api/idempotent_requests\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: INSERT\",\"url\":\"https://www.postgresql.org/docs/current/sql-insert.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Stripe Documentation: Webhooks\",\"url\":\"https://docs.stripe.com/webhooks\"},{\"@type\":\"CreativeWork\",\"name\":\"Exactly-once processing in Amazon SQS - Amazon Simple Queue Service\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/FIFO-queues-exactly-once-processing.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon SQS visibility timeout - Amazon Simple Queue Service\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-visibility-timeout.html\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-08\",\"description\":\"At least once vs exactly once delivery: networks can't deliver exactly once, so pair at-least-once delivery with an idempotent consumer. Learn the pattern.\",\"headline\":\"At least once vs exactly once delivery: How to pick\",\"image\":\"https://api.birchseek.com/m/F8ZMqfCdWemMOxliz2XSjBzXXrRi4F2e.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/exactly-once-delivery#webpage\"},\"keywords\":[\"at least once vs exactly once delivery\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/exactly-once-delivery#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q848010\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\"},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2081413\"},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\"},{\"@id\":\"https://www.wikidata.org/wiki/Q4033880\"},{\"@id\":\"https://www.wikidata.org/wiki/Q9158\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1912},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - delivery guarantees
  - idempotency
  - message queues
  - exactly-once
  - kafka
  - sqs
title: "At least once vs exactly once delivery: How to pick"
updatedDate: "2026-12-27"
---

**For at least once vs exactly once delivery, no network delivers a message exactly once, so "exactly once" means an exactly-once effect: at-least-once delivery plus an idempotent consumer that ignores repeats. Use at-most-once only for signals nobody will miss, and pick the cheapest design that keeps a duplicate or a loss within what the flow can tolerate.**

A payment-queue consumer restarts mid-batch. The broker never received acks for the last few messages, so it delivers them again, and some arrive twice.

Anyone running a queue-based system meets the at least once vs exactly once delivery choice after a restart, a retry or a lost ack. The [delivery guarantee](https://cogore.com/learn/delivery) is chosen per flow, and the consumer is written so that a repeat does not charge a card twice.

> **Key Takeaways**
> - Keep dedupe records longer than the longest redelivery delay, or a late duplicate looks new.
> - A vendor's exactly-once guarantee ends at its own system boundary, so an outside API call needs its own idempotency.
> - Retries add arrival rate on top of the original load, which matters most on a consumer near saturation.
> - A dedupe key in Redis and a row in the database can split on a crash; commit both in one transaction.

## At least once vs exactly once delivery: which does each flow need?

Each flow needs the cheapest guarantee whose duplicate or loss it can survive, so choose for each flow, not once for the platform.

![Illustration for At least once vs exactly once delivery: which does each flow need?](/blog/exactly-once-delivery/image-1-f782ad0884ea.webp)

| Flow | Cost of a duplicate | Cost of a lost message | Guarantee to pick |
| --- | --- | --- | --- |
| Payments | Customer charged twice | Paid order never recorded | At-least-once plus idempotency key |
| Inventory | Stock count drifts up or down | Stock count drifts the other way | At-least-once plus idempotent update |
| Email | One repeated message | Receipt never arrives | At-least-once, dedupe if cheap |
| Metrics | Slightly inflated counter | One missing sample | At-most-once |

The payments row relies on [idempotency](https://cogore.com/learn/idempotency). A retry with the same key is safe because the receiving side treats a repeated key as the same request.

At-most-once is a legitimate pick for the metrics row. A message is delivered zero or one times, so it is never duplicated but can be silently lost. If nobody will miss one sample, skipping retries removes the dedupe store and the retry load.

| | Idempotent consumer on a queue | Transactional pipeline |
| --- | --- | --- |
| Guarantees | One effect per key, if the dedupe record and the write commit together | One effect inside the pipeline's own transaction boundary |
| Cost to run | A dedupe table and a stable key | Coordination across every stage |
| Breaks when | The record expires or is lost | A step sits outside the boundary |

The exactly-once effect comes from at-least-once delivery plus deduplication or transactions. On a plain queue, the idempotent consumer is usually the cheaper route to that effect. A pipeline earns its coordination cost only when several stages must commit as one.

## Can a network deliver a message exactly once?

A network can't guarantee exactly-once delivery. A sender that gets no ack can't tell a lost message from a lost ack. Systems that claim exactly once make the effect happen once, with idempotent writes or with a transaction that records the message id alongside the business change.

After a missing ack, the sender faces four outcomes it can't tell apart:

- The message never arrived.
- The consumer crashed before processing it.
- The consumer processed it, but the ack was lost.
- The ack is only late.

Suppose 0.5% of 10,000 sends get no ack, and 20 of those were already processed.

```text
Assumption: 10,000 messages sent
Assumption: 0.5% get no ack
Ambiguous cases = 10,000 x 0.005 = 50
Assumption: 20 of those 50 were already processed
Resend all 50 -> 30 first deliveries, 20 duplicates
```

The sender has to resend all 50. It can't skip any without risking a loss. The 20 that were already processed arrive twice.

Brokers do the same thing. [RabbitMQ's documentation](https://www.rabbitmq.com/docs/confirms) says that with manual acknowledgements, "any delivery (message) that was not acked is automatically requeued when the channel (or connection) on which the delivery happened is closed."

The [Fischer, Lynch and Paterson (FLP) paper](https://groups.csail.mit.edu/tds/papers/Lynch/jacm85.pdf) is a different result. It covers consensus in an asynchronous system with a faulty process, so it doesn't explain lost acks.

Cogore's [delivery guarantees concept page](https://cogore.com/learn/delivery) sets the three guarantee levels side by side.

## How do you build a consumer that makes duplicates harmless?

A consumer makes duplicates harmless when it writes the dedup record and the business change in one database transaction, with a unique constraint on the message id as the last guard.

Here's the danger: the gap between the side effect and the record of it. If a consumer writes a row and crashes before it saves the message id, the broker never sees an ack and redelivers.

With the record in a separate store, such as Redis, the window stays open:

1. The consumer checks Redis and finds the id unseen.
2. It writes the order row to the database.
3. It crashes before setting the Redis key.
4. The broker redelivers, Redis still says unseen, and the write runs again.

The fix puts both writes in one transaction:

```sql
BEGIN;
INSERT INTO processed_messages (message_id) VALUES ($1) ON CONFLICT DO NOTHING;
-- 0 rows inserted: ROLLBACK, ack, stop (repeat delivery)
-- 1 row inserted: apply the business write, then COMMIT
COMMIT;
```

[The PostgreSQL INSERT documentation](https://www.postgresql.org/docs/current/sql-insert.html) says "ON CONFLICT DO NOTHING simply avoids inserting a row as its alternative action." Its command tag also reports how many rows were inserted, so the consumer can tell a first delivery from a repeat.

The primary key on `message_id` lets only one of two concurrent redeliveries insert the id.

This closes the window only when the business write and the dedup table live in the same database. An external API call inside the transaction can't be rolled back, so it needs its own idempotency key.

Three design choices each have a failure mode:

- The key should be an event id that the producer sets once per business event and reuses on every retry. A fresh id per attempt defeats dedup. A natural key catches duplicates from two different producers, but it blocks legitimate repeats such as two refunds on one order.
- The window must outlast the longest redelivery path, including the retry schedule and dead-letter replay. Stripe says it attempts [webhook delivery](https://docs.stripe.com/webhooks) "for up to three days" and removes [idempotency keys](https://docs.stripe.com/api/idempotent_requests) "after they're at least 24 hours old". Stripe also advises logging processed event IDs.
- The store decides what survives a failure. A cache restart or failover reopens the window for everything in flight, and a table grows until you delete old rows, so cleanup must respect the window.

When the window expires, a late duplicate looks like a new event and applies again. A business-level unique constraint, such as one charge per order id, catches it.

Dedup by id doesn't stop a late, older update from overwriting a newer one. A version or sequence check on the row handles that case.

## How many redeliveries must a consumer absorb?

A consumer must absorb the original arrival rate plus every redelivery. If a payment queue takes 2,000 req/s and 1% of acks time out, the consumer sees 2,020 req/s.

```text
Assumption: arrival rate            = 2,000 req/s
Assumption: acks that time out      = 1%
Redeliveries = 0.01 x 2,000         = 20 req/s
Arrivals     = 2,000 + 20           = 2,020 req/s
Assumption: consumer capacity       = 2,000 req/s
Excess       = 2,020 - 2,000        = 20 req/s (queue grows)

Assumption: dedupe window           = 24 h (86,400 s)
Assumption: row size                = 50 bytes
Rows  = 2,000 x 86,400              = 172,800,000
Bytes = 172,800,000 x 50            = 8,640,000,000 (about 8.6 GB, before index overhead)
```

That's saturation. At exactly 2,000 req/s of capacity, the consumer has no headroom. The queue grows, acks arrive later, more of them time out, and retries compound. A restart that replays an unacked backlog adds a burst on top.

The same rate sizes the dedupe table: with a 24-hour window and 50-byte rows, it holds about 8.6 GB before index overhead.

Three controls limit the damage, and each has a cost:

- [Backpressure](https://cogore.com/learn/backpressure) slows producers, so callers wait longer.
- [Load shedding](https://cogore.com/learn/load-shedding) drops low-value work, and a payment you shed is a payment lost.
- A [circuit breaker](https://cogore.com/learn/circuit-breaker) stops retries into a failing dependency, and the backlog waits until it closes.

You can build this board in the [sandbox](https://cogore.com/sandbox): a queue, a consumer part and a database, with the extra 20 req/s added as load.

## Where at least once vs exactly once delivery stops in SQS and at system edges

Each vendor's guarantee ends at its own system's edge. In SQS FIFO, it covers duplicate sends, not your side effects.

Here's how that plays out in SQS.

[The SQS Developer Guide](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/FIFO-queues-exactly-once-processing.html) says that if you retry SendMessage "within the 5-minute deduplication interval, Amazon SQS doesn't introduce any duplicates into the queue."

Receiving works differently: SQS sets a [visibility timeout](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-visibility-timeout.html), so if your consumer writes to its database but misses the delete, the message returns and the write runs twice.

At a call to an external database or API, these guarantees stop, so the consumer needs an idempotency key or a transaction on that side. Check any exactly-once claim for the effect it covers, the systems it spans and where its transaction boundary sits:

- Queue (SQS FIFO): sends are deduplicated for 5 minutes, your side effect is not.
- Stream processor: only what sits inside its own transaction boundary is covered.
- HTTP call: it holds only if the receiver honors your idempotency key.

## Frequently asked questions

### What is the difference between delivery semantics and processing semantics?

Delivery semantics count how many times a broker hands a message to a consumer. Processing semantics count how many times its effect lands in the system. A broker can deliver twice and still produce one effect if the consumer is idempotent.

### Can I use Redis SET NX for the dedup record?

Redis works as a fast pre-check, but a Redis write and a database write are two systems. A crash between them reopens the duplicate window, so the database must hold the final unique constraint, in the same transaction as the business write.

### Do webhook receivers need to handle duplicates?

Receivers must handle duplicates, because senders retry on timeouts. [Stripe's webhook documentation](https://docs.stripe.com/webhooks) says endpoints "might occasionally receive the same event more than once", so store each event ID you process and skip repeats.

## Break a restarting payment consumer on the board

Next, test the load side of at least once vs exactly once delivery. Build a payment queue with a consumer part and a database, add the redelivery share to the arrival rate as extra load, and see which part saturates first. Then change parts until every target passes.

[Play level 1](https://cogore.com/play/signal-01) to see how targets, limits and stars work. For a larger board, try the [payments platform challenge](https://cogore.com/c/stripe-payments).

The [level map](https://cogore.com/map) leads on to the Queue and Guard worlds.

## Sources

[Consumer Acknowledgements and Publisher Confirms | RabbitMQ](https://www.rabbitmq.com/docs/confirms) · [Impossibility of Distributed Consensus with One Faulty…](https://groups.csail.mit.edu/tds/papers/Lynch/jacm85.pdf) · [PostgreSQL Documentation: INSERT](https://www.postgresql.org/docs/current/sql-insert.html) · [Stripe Documentation: Webhooks](https://docs.stripe.com/webhooks) · [Stripe API Reference: Idempotent requests](https://docs.stripe.com/api/idempotent_requests) · [Exactly-once processing in Amazon SQS - Amazon Simple Queue…](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/FIFO-queues-exactly-once-processing.html) · [Amazon SQS visibility timeout - Amazon Simple Queue Service](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-visibility-timeout.html)

Facts checked on 5 December 2026 against 7 sources.
