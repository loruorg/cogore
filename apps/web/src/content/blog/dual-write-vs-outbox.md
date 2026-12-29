---
description: Dual write or outbox? For system design dual write vs outbox, pick the cheaper design that meets your loss target. Compare costs, lag and a broker outage.
faq:
  - answer: "Use a transactional outbox when losing or inventing an event is costly and you can't put the database and broker in one transaction. A plain dual write is acceptable when events are best effort, a periodic job can repair them, or consumers can rebuild state from the database."
    question: When should I use the outbox instead of a plain dual write?
  - answer: The outbox pattern gives at-least-once delivery rather than exactly-once delivery. If the relay crashes after it publishes but before it marks the row sent, it republishes that event on restart. Consumers must dedupe, for example by event ID, because the same event can arrive more than once.
    question: Does the outbox pattern give exactly-once delivery?
  - answer: Retrying the publish after the commit is not reliable. A crash after the commit erases the retry, because the retry only lived in process memory. A timeout leaves you not knowing whether the broker got the message, so retrying risks a duplicate and giving up risks a loss.
    question: "Can't I just retry the broker publish after the commit?"
  - answer: Delete rows once the relay marks them sent, or move them to an archive table. Partitioning the table by time lets you drop whole old partitions instead of running large deletes. Set the retention window to match how far back you might need to replay events.
    question: How do I stop the outbox table from growing forever?
image: /blog/dual-write-vs-outbox/featured-8d7ddb23c35a.webp
image_alt: "Illustration for System design dual write vs outbox: How to pick"
publishDate: "2026-11-22"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/dual-write-vs-outbox#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q848010\",\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q6821765\",\"@type\":\"Thing\",\"description\":\"software that intermediates messages between services or applications\",\"name\":\"Message broker\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Message_broker\",\"https://www.wikidata.org/wiki/Q6821765\",\"https://www.google.com/search?kgmid=/m/026153p\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-22\",\"description\":\"Dual write or outbox? For system design dual write vs outbox, pick the cheaper design that meets your loss target. Compare costs, lag and a broker outage.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Use a transactional outbox when losing or inventing an event is costly and you can't put the database and broker in one transaction. A plain dual write is acceptable when events are best effort, a periodic job can repair them, or consumers can rebuild state from the database.\"},\"name\":\"When should I use the outbox instead of a plain dual write?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"The outbox pattern gives at-least-once delivery rather than exactly-once delivery. If the relay crashes after it publishes but before it marks the row sent, it republishes that event on restart. Consumers must dedupe, for example by event ID, because the same event can arrive more than once.\"},\"name\":\"Does the outbox pattern give exactly-once delivery?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Retrying the publish after the commit is not reliable. A crash after the commit erases the retry, because the retry only lived in process memory. A timeout leaves you not knowing whether the broker got the message, so retrying risks a duplicate and giving up risks a loss.\"},\"name\":\"Can't I just retry the broker publish after the commit?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Delete rows once the relay marks them sent, or move them to an archive table. Partitioning the table by time lets you drop whole old partitions instead of running large deletes. Set the retention window to match how far back you might need to replay events.\"},\"name\":\"How do I stop the outbox table from growing forever?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q2081413\",\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q368988\",\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q5071831\",\"@type\":\"Thing\",\"description\":\"techniques used to track the data that has changed in a database to allow reacting to the changes\",\"name\":\"Change data capture\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Change_data_capture\",\"https://www.wikidata.org/wiki/Q5071831\",\"https://www.google.com/search?kgmid=/m/09lfd2\"]}],\"name\":\"System design dual write vs outbox: How to pick\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/5t02hEFUm3WPJszJ1BmtRfPqgVujSab4.webp\"},\"url\":\"https://cogore.com/blog/dual-write-vs-outbox\"},{\"@id\":\"https://cogore.com/blog/dual-write-vs-outbox#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q848010\"},{\"@id\":\"https://www.wikidata.org/wiki/Q6821765\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Consumer Acknowledgements and Publisher Confirms | RabbitMQ\",\"url\":\"https://www.rabbitmq.com/docs/confirms\"},{\"@type\":\"CreativeWork\",\"name\":\"Transactional outbox pattern - AWS Prescriptive Guidance\",\"url\":\"https://docs.aws.amazon.com/prescriptive-guidance/latest/cloud-design-patterns/transactional-outbox.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: SELECT\",\"url\":\"https://www.postgresql.org/docs/current/sql-select.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Outbox Event Router\",\"url\":\"https://debezium.io/documentation/reference/stable/transformations/outbox-event-router.html\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-22\",\"description\":\"Dual write or outbox? For system design dual write vs outbox, pick the cheaper design that meets your loss target. Compare costs, lag and a broker outage.\",\"headline\":\"System design dual write vs outbox: How to pick\",\"image\":\"https://api.birchseek.com/m/5t02hEFUm3WPJszJ1BmtRfPqgVujSab4.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/dual-write-vs-outbox#webpage\"},\"keywords\":[\"system design dual write vs outbox\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/dual-write-vs-outbox#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q2081413\"},{\"@id\":\"https://www.wikidata.org/wiki/Q368988\"},{\"@id\":\"https://www.wikidata.org/wiki/Q5071831\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":3034},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - dual write
  - transactional outbox
  - system design
  - change data capture
  - idempotency
  - message broker
title: "System design dual write vs outbox: How to pick"
updatedDate: "2026-12-27"
---

**For system design dual write vs outbox, pick the cheaper design that still meets your loss target. A dual write costs less but loses or invents events when a crash or broker outage lands between its two writes. A transactional outbox adds a write and a relay, and delivers at least once, delayed by its read method.**

You save an order and the row commits. Then the process dies, or the broker call fails, and billing, shipping and email never hear about it. A database write and a broker publish aren't atomic, so a failure between them leaves the two out of step.

This gap applies to any service that saves a row and then publishes an event. After reading, you can compare three dual write orderings, run the arithmetic for a broker outage, and pick a design for your own flow with a stop condition.

> **Key Takeaways**
> - In the worked outage, the database saturates at 500 orders/s, before the relay's 1,000 events/s limit binds.
> - A relay crash after a publish but before the mark-as-sent write republishes the event, so every consumer needs idempotency.
> - Polling adds up to one poll interval of lag. Log tailing has no poll interval but adds a connector to run.
> - Reordering the two writes of a dual write moves the failure but never removes it.

## What is the dual write problem?

The dual write problem appears when one request changes two separate systems, usually a database and a message broker, with two independent writes and no shared transaction. If the process crashes or one call fails between the writes, one system has the change and the other doesn't.

![Illustration for What is the dual write problem?](/blog/dual-write-vs-outbox/image-1-d4970140d826.webp)

A database transaction can't repair this because it only covers the database. The broker commits on its own, and nothing coordinates the two.

The order of the two writes decides how the disagreement shows up:

- Lost event: the database commits, then the publish fails or the process dies. Billing and shipping never hear about the order.
- Phantom event: the publish succeeds, then the commit fails. Consumers act on an order that doesn't exist, a ghost order.
- Lock held during a broker call: the publish runs inside the transaction, so row locks stay held while the code waits on the broker.

The transactional outbox removes the second write: the event becomes a row in the same transaction as the order. The [dual write vs outbox comparison](https://cogore.com/vs/dual-write-vs-outbox) runs both designs on the same board.

## What goes wrong in each dual write ordering?

Each dual write ordering fails at a different point, and reordering the two writes only moves the failure.

| Ordering | On a crash or broker failure | Downstream sees | Customer sees |
| --- | --- | --- | --- |
| Publish after commit | Commit succeeds, publish never happens | Nothing (lost event) | Order saved, no email or shipment |
| Publish before commit | Event goes out, commit fails or process dies | An event for an order that doesn't exist (phantom event) | Checkout error, no order |
| Publish inside the transaction | Transaction stays open during the broker call | Slow events, and a phantom event if the crash lands before commit | Slow checkout |

Publish after commit looks safest because the database commits first, so the order itself is never wrong. Its failure is a lost event. It's silent.

The request returned success and no downstream service errors, so the gap appears only when someone asks where a package is. In production it looks like a ghost order, or a shipment that never left.

Publish before commit flips the risk. If the commit fails or the process dies after the publish, billing and shipping act on an order the database never stored.

Publish inside the transaction tries to close the gap by waiting for the broker. [The RabbitMQ documentation](https://www.rabbitmq.com/docs/confirms) says that for routable messages, "the basic.ack is sent when a message has been accepted by all the queues."

Waiting for that acknowledgment means the database holds its locks and an open transaction for the whole broker round trip. A slow broker becomes a slow database.

A crash after the acknowledgment but before the commit still leaves a phantom event. The wait narrows the window without closing it.

Each ordering fits a narrow case:

- Publish after commit: events where a lost one can be repaired by hand or costs little.
- Publish before commit: a notification where a phantom event does no harm.
- Publish inside the transaction: low write volume, where a stalled transaction blocks few other requests.

## Why do retries and two-phase commit not fix a dual write?

Retries don't fix a dual write because a retry loop can't survive a crash or settle a timeout, and two-phase commit fixes atomicity only by letting a coordinator failure block its participants.

A crash erases the intent to retry. A retry loop lives in process memory. Say the order row commits, the broker call fails, and the loop waits to try again.

If the process dies in that gap, the loop dies with it. Nothing durable remembers that an event is owed, so billing never hears about the order.

A timeout leaves the outcome unknown. When the broker call times out, the broker may have accepted the message and only the acknowledgment was lost.

A retry can then publish the event twice, and giving up can lose it. The caller can't tell which case it is in.

Retries with no backoff add a separate hazard: they hammer a broker that's already struggling.

Two-phase commit trades the gap for blocking. A coordinator asks each participant (here, the database and the broker) to prepare, and each votes yes or no. A participant that has voted yes has promised it can commit, so it must wait for the coordinator's decision.

If the coordinator fails before it sends that decision, the participant stays blocked and keeps its locks, and other requests queue behind them. Two-phase commit also requires the broker to take part as a participant.

The outbox avoids both problems. It writes the event as a row in the same transaction as the order, which makes the intent to publish durable inside the one database that already commits.

You can build a delivery path of your own and watch it fail in one of the [system design challenges](https://cogore.com/challenges).

## How does the transactional outbox work, and what does it guarantee?

A transactional outbox writes the business row and an event row to an outbox table in one database transaction. A separate relay reads unsent rows, publishes them to the broker, then marks them sent. Delivery is at least once, so a crash between publish and mark can send a duplicate.

The write side is two inserts and one commit:

```sql
BEGIN;
INSERT INTO orders (id, customer_id, status)
VALUES ('ord-1', 'cus-1', 'placed');
INSERT INTO outbox (id, aggregate_id, event_type, payload, created_at, sent_at)
VALUES ('evt-1', 'ord-1', 'OrderPlaced', '{"order_id":"ord-1"}', now(), NULL);
COMMIT;
```

Both rows commit or neither does. The business data and the event go into one database transaction, and the event waits in an outbox table.

The relay is a loop: select rows where `sent_at` is NULL, oldest first, publish each one, then set `sent_at`.

[AWS Prescriptive Guidance](https://docs.aws.amazon.com/prescriptive-guidance/latest/cloud-design-patterns/transactional-outbox.html) frames the pattern as the fix for dual writes, which occur when "a single operation involves both a database write operation and a message or event notification."

The duplicate window opens between the last two steps of that loop:

```text
t1  relay reads evt-1 (sent_at is NULL)
t2  relay publishes evt-1
t3  broker accepts evt-1 and confirms
t4  relay crashes before it sets sent_at
t5  relay restarts, evt-1 still has sent_at NULL
t6  relay publishes evt-1 again
```

The confirm at t3 tells the relay the broker has the message.

The `sent_at` update is a separate database write that no broker confirm covers. Marking before publishing would swap the duplicate for a lost event.

The relay can crash after it publishes a message and before it records that. So the consumer must be idempotent, for example by keeping the ids of the messages that it has processed.

Each consumer therefore stores the event IDs it has handled and skips an ID it has seen. [Cogore's concept pages](https://cogore.com/learn) cover idempotency, and the [payments platform challenge](https://cogore.com/c/stripe-payments) practices it with idempotency keys.

The guarantee is at least once from commit to broker. End to end it's never exactly once: the consumer's dedupe turns repeated delivery into one effect.

## Outbox polling vs change data capture: how should the table be read?

The relay reads the outbox table either by polling it with a query or by tailing the database's transaction log, which is [change data capture](https://cogore.com/learn).

| | Polling publisher | Transaction log tailing |
| --- | --- | --- |
| What it reads | Outbox table, by query | Database log |
| Added lag | Up to one poll interval | No poll interval |
| Added database load | One read query per poll | No extra read query |
| What you run | The relay, plus an index on unsent rows | A connector and its operations |

A polling publisher reads the outbox table at a fixed interval and publishes the new rows.

An event that commits just after a poll waits up to one full interval. A shorter interval cuts that wait and adds read queries, and the index on unsent rows keeps each poll from scanning rows already sent.

[The Debezium outbox event router documentation](https://debezium.io/documentation/reference/stable/transformations/outbox-event-router.html) opens with: "The outbox pattern is a way to safely and reliably exchange data between multiple (micro) services."

Several relays can share one table with `SELECT ... FOR UPDATE SKIP LOCKED`. [The PostgreSQL SELECT documentation](https://www.postgresql.org/docs/current/sql-select.html) says that with SKIP LOCKED, "any selected rows that cannot be immediately locked are skipped."

The same page adds that this "can be used to avoid lock contention with multiple consumers accessing a queue-like table." It also warns that "Skipping locked rows provides an inconsistent view of the data."

A relay can also fail in two ways that have nothing to do with the table design:

- Locks held across the broker call. If the relay keeps row locks and a transaction open while it publishes, a slow broker holds database resources. Claim a batch in a short transaction, then publish outside it.
- Immediate retries. If the relay retries at once after a broker error, an outage becomes a busy loop. Wait a growing delay between attempts.

Polling suits a single database where you'd rather not run another component and can accept up to one poll interval of added lag. Log tailing suits a system where added lag and extra read queries matter more than operating a connector.

## System design dual write vs outbox under a broker outage: the numbers

Under a 10-minute broker outage, a dual write loses 120,000 events and an outbox delivers the same events late, with the last one about 150 seconds behind. Every input is an assumption, not a measurement: 200 orders/s, an outage of 600 s, a 1 s poll interval and a relay that publishes 1,000 events/s.

| Criterion | Dual write | Outbox |
| --- | --- | --- |
| Events lost in the outage | 120,000 | 0 |
| Delay after recovery | none, lost events never arrive | up to 1 s poll lag plus 150 s drain |
| Extra writes per order | 0 | 1 |
| Extra parts | none | relay, outbox table |
| Recovery | manual repair | backlog drains |
| Limit hit first | broker availability | database writes at 500 orders/s |

```text
dual write lost = 200 x 600 = 120,000 events
outbox backlog  = 200 x 600 = 120,000 events
drain time      = 120,000 / (1,000 - 200) = 150 s
extra poll lag  <= 1 s
relay capped at 500/s: 120,000 / (500 - 200) = 400 s
```

The dual write loses that many events only if its failed publishes have no durable retry. The outbox keeps every event as a row it can count.

At 02:47 the pager goes off. The customer sees a successful order in both designs. What differs is what downstream services see and how recovery works.

```text
Dual write
02:47     Pager. Broker down. Orders succeed. Publishes fail, nothing is recorded.
02:57     Broker back. Billing and shipping never heard of 120,000 orders.
Next      Manual repair: diff orders against events, republish the gaps.

Outbox
02:47     Pager. Broker down. Orders succeed. Event rows pile up unsent.
02:57     Broker back. Relay publishes 1,000 events/s.
02:59:30  Backlog empty. Downstream saw each event up to 150 s late.
```

The outbox costs one extra insert per order, a relay part that polls the database, and a table that grows. At 200 rows/s the table gains 200 x 86,400 = 17,280,000 rows/day.

At an assumed 300 bytes per row, that's about 5.2 GB/day, so delete sent rows, archive them, or drop old partitions.

Assume the database sustains 1,000 writes/s and the relay marks rows sent in batches, which makes those writes negligible. Two writes per order then saturate the database at 500 orders/s.

The relay's 1,000 events/s limit only binds at 1,000 orders/s, so the database saturates first.

A relay that catches up can flood consumers, so cap its publish rate with [backpressure](https://cogore.com/learn). The 500/s line in the arithmetic shows the price: the drain stretches from 150 s to 400 s.

Alert on the age of the oldest unsent row. A growing age means the relay is stuck or behind.

A dual write fits events you can lose or rebuild, where 120,000 missing messages after an outage is acceptable. The outbox fits events that must follow every committed order, where minutes of delay cost less than a manual repair.

The [dual write vs outbox comparison](https://cogore.com/vs/dual-write-vs-outbox) runs both designs as a deterministic simulation on one stated case, and it claims no results beyond that run. To practice reading a design under load first, [play level 1](https://cogore.com/play/signal-01).

## System design dual write vs outbox: when is a plain dual write fine?

A plain dual write is fine when a lost event costs little or something can repair it, and you need the outbox when a lost event leaves money, stock or user-visible state wrong.

Stay with a dual write when:

- The event is best effort, such as a cache hint or an analytics ping.
- A periodic reconciliation job can find and repair the gaps.
- Consumers can rebuild their state by reading the database.

Use the outbox when:

- A lost event means money, inventory or user-visible state diverges.
- Nothing reconciles the two sides after a failure.
- Another team relies on the event, so you can't repair their data yourself.

Three questions settle the choice:

1. What does one lost event cost? Price it in refunds, oversold stock or support tickets.
2. Can anything repair it? A reconciliation job or a rebuild from the database counts. Hoping someone notices doesn't.
3. Can the team run a relay or a change data capture connector? If not, a dual write with reconciliation may be safer than an outbox nobody watches.

The cheaper design that still passes the loss target wins. In the worked broker outage, the order flow fails that target under a dual write, because the lost order events never arrive, so the outbox earns its extra write and its relay.

An analytics ping on the same board would pass with a dual write and cost less.

The pattern applies inside a monolith too. One database and one queue give you the same two writes and the same gap between them.

To see the verdict yourself, build both designs on an empty board in the [Cogore sandbox](https://cogore.com/sandbox) and run the same outage against each.

## System design dual write vs outbox: frequently asked questions

### When should I use the outbox instead of a plain dual write?

Use a transactional outbox when losing or inventing an event is costly and you can't put the database and broker in one transaction. A plain dual write is acceptable when events are best effort, a periodic job can repair them, or consumers can rebuild state from the database.

### Does the outbox pattern give exactly-once delivery?

It gives at-least-once delivery. If the relay crashes after it publishes but before it marks the row sent, it republishes that event on restart. Consumers must dedupe, for example by event ID.

### Can't I just retry the broker publish after the commit?

Not reliably, because a crash after the commit erases a retry that only lived in process memory. A timeout leaves you not knowing whether the broker got the message, so retrying risks a duplicate and giving up risks a loss.

### How do I stop the outbox table from growing forever?

Delete rows once the relay marks them sent, or move them to an archive table. Partitioning the table by time lets you drop whole old partitions instead of running large deletes. Set the retention window to match how far back you might need to replay events.

## What to do next

**Today:** List every place your code writes to a database and then publishes to a broker. Put a cost on one lost event for each, in refunds, support tickets or wrong stock. Where the cost is small, or something repairs it, a plain dual write is fine and you can stop.

**This week:** For each high-cost flow, sketch the outbox table, the relay and the consumer's idempotency check. That check absorbs the duplicate after a crash between publish and mark.

**Then:** Finish the system design dual write vs outbox choice by picking polling or change data capture for the relay. Choose by the lag you can accept and the components you can run.

Run the same order flow through the same broker outage yourself. [Play level 1](https://cogore.com/play/signal-01), then use the [level map](https://cogore.com/map) to find the Queue and Guard worlds.

## Sources

[Consumer Acknowledgements and Publisher Confirms | RabbitMQ](https://www.rabbitmq.com/docs/confirms) · [Transactional outbox pattern - AWS Prescriptive Guidance](https://docs.aws.amazon.com/prescriptive-guidance/latest/cloud-design-patterns/transactional-outbox.html) · [Outbox Event Router](https://debezium.io/documentation/reference/stable/transformations/outbox-event-router.html) · [PostgreSQL Documentation: SELECT](https://www.postgresql.org/docs/current/sql-select.html)

Facts checked on 19 November 2026 against 4 sources.
