---
description: "System design queue dead letter handling in 4 decisions: classify failures, cap retries, assign a DLQ owner, and redrive at a bounded rate. Learn the math."
faq:
  - answer: "Dead letter handling is the policy for messages a consumer keeps failing: classify the failure, cap the attempts, park the message in a separate queue, give that queue an owner, and redrive it later. The cap keeps one bad message from tying up workers."
    question: What is dead letter handling in a message queue?
  - answer: A good maxReceiveCount has no universal value, so derive it. Each poison message costs N receives of worker time, and a low N dead-letters messages that a retry would have saved. Pick the highest N whose extra load your workers absorb and whose recoverable-failure loss you accept, using the retry budget arithmetic.
    question: What is a good maxReceiveCount?
  - answer: "Kafka Connect has one for sink connectors, and plain consumers build their own. Kafka's documentation describes errors.deadletterqueue.topic.name as the topic used as the dead letter queue for messages that fail in a sink connector. A consumer application publishes the failed record to a separate topic after its retry limit."
    question: Does Kafka have a dead letter queue?
  - answer: "You should redrive automatically only behind three guards: a rate limit below the dependency's spare capacity, idempotent consumers so replays don't repeat side effects, and a stop condition that halts the replay when failures return. Without them, a bulk replay hits a part that already struggled."
    question: Should I redrive automatically?
image: /blog/queue-dead-letter-handling/featured-b14a9596a60c.webp
image_alt: "Illustration for System design queue dead letter handling: 4 steps"
publishDate: "2026-11-09"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/queue-dead-letter-handling#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q17037311\",\"@type\":\"Thing\",\"description\":\"term used in message queueing\",\"name\":\"Dead letter queue\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Dead_letter_queue\",\"https://www.wikidata.org/wiki/Q17037311\",\"https://www.google.com/search?kgmid=/m/0_t_jh6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1065525\",\"@type\":\"Thing\",\"description\":\"means of interprocess communication in software engineering\",\"name\":\"Message queue\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Message_queue\",\"https://www.wikidata.org/wiki/Q1065525\",\"https://www.google.com/search?kgmid=/m/027jdt\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-09\",\"description\":\"System design queue dead letter handling in 4 decisions: classify failures, cap retries, assign a DLQ owner, and redrive at a bounded rate. Learn the math.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Dead letter handling is the policy for messages a consumer keeps failing: classify the failure, cap the attempts, park the message in a separate queue, give that queue an owner, and redrive it later. The cap keeps one bad message from tying up workers.\"},\"name\":\"What is dead letter handling in a message queue?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A good maxReceiveCount has no universal value, so derive it. Each poison message costs N receives of worker time, and a low N dead-letters messages that a retry would have saved. Pick the highest N whose extra load your workers absorb and whose recoverable-failure loss you accept, using the retry budget arithmetic.\"},\"name\":\"What is a good maxReceiveCount?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Kafka Connect has one for sink connectors, and plain consumers build their own. Kafka's documentation describes errors.deadletterqueue.topic.name as the topic used as the dead letter queue for messages that fail in a sink connector. A consumer application publishes the failed record to a separate topic after its retry limit.\"},\"name\":\"Does Kafka have a dead letter queue?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"You should redrive automatically only behind three guards: a rate limit below the dependency's spare capacity, idempotent consumers so replays don't repeat side effects, and a stop condition that halts the replay when failures return. Without them, a bulk replay hits a part that already struggled.\"},\"name\":\"Should I redrive automatically?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1859284\",\"@type\":\"Thing\",\"description\":\"mechanism for interprocess communication\",\"name\":\"Message passing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Message_passing\",\"https://www.wikidata.org/wiki/Q1859284\",\"https://www.google.com/search?kgmid=/m/04swmt\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\",\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q368988\",\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2081413\",\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q60749732\",\"@type\":\"Thing\",\"description\":\"computing issue where sending a message fails too many times\",\"name\":\"Poison message\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Poison_message\",\"https://www.wikidata.org/wiki/Q60749732\",\"https://www.google.com/search?kgmid=/g/11gw34twkx\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q4033880\",\"@type\":\"Thing\",\"description\":\"service offered by Amazon Web Services\",\"name\":\"Amazon Simple Queue Service\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_Simple_Queue_Service\",\"https://www.wikidata.org/wiki/Q4033880\",\"https://www.google.com/search?kgmid=/m/02rsnml\"]}],\"name\":\"System design queue dead letter handling: 4 steps\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/Klh7gFJ9bkJFaDz6GMU5BmzwHtG1pWcq.webp\"},\"url\":\"https://cogore.com/blog/queue-dead-letter-handling\"},{\"@id\":\"https://cogore.com/blog/queue-dead-letter-handling#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q17037311\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1065525\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Configure dead-letter queue redrive in Amazon SQS\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-configure-dead-letter-queue-redrive.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Dead Letter Exchanges | RabbitMQ\",\"url\":\"https://www.rabbitmq.com/docs/dlx\"},{\"@type\":\"CreativeWork\",\"name\":\"Quorum Queues | RabbitMQ\",\"url\":\"https://www.rabbitmq.com/docs/quorum-queues\"},{\"@type\":\"CreativeWork\",\"name\":\"Using dead-letter queues in Amazon SQS\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-dead-letter-queues.html\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-09\",\"description\":\"System design queue dead letter handling in 4 decisions: classify failures, cap retries, assign a DLQ owner, and redrive at a bounded rate. Learn the math.\",\"headline\":\"System design queue dead letter handling: 4 steps\",\"image\":\"https://api.birchseek.com/m/Klh7gFJ9bkJFaDz6GMU5BmzwHtG1pWcq.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/queue-dead-letter-handling#webpage\"},\"keywords\":[\"system design queue dead letter handling\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/queue-dead-letter-handling#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1859284\"},{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\"},{\"@id\":\"https://www.wikidata.org/wiki/Q368988\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2081413\"},{\"@id\":\"https://www.wikidata.org/wiki/Q60749732\"},{\"@id\":\"https://www.wikidata.org/wiki/Q4033880\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":3056},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - dead letter queue
  - system design
  - message queues
  - retries
  - redrive
  - async pipelines
title: "System design queue dead letter handling: 4 steps"
updatedDate: "2026-12-27"
---

**System design queue dead letter handling comes down to four decisions, made in order. Classify the failure, then cap attempts with arithmetic so the worst-case time to the dead letter queue is known. Give that queue an owner who is alerted on the age of its oldest message, and redrive it at a bounded rate with a stop condition.**

Assume 10 workers finish 10 msg/s each and 95 msg/s arrive. One malformed message fails in 100 ms and returns with no backoff, so it holds one worker full time. Capacity drops from 100 to 90 msg/s, the backlog grows 5 msg/s, and the pager goes off.

This is for engineers who design or review async pipelines, or who are preparing for a system design interview. After reading, you can decide how your queue should treat that message, and after how many attempts.

> **Key Takeaways**
> - Attempt count alone misclassifies failures: an outage burns attempts on healthy messages.
> - Each poison message costs N receives: at an assumed 100 ms per attempt, N × 100 ms of worker time.
> - Redrive is a traffic burst: with an assumed 100 msg/s capacity and 95 msg/s live, replay must stay under 5 msg/s.
> - If most traffic reaches the DLQ, stop the release.

## System design queue dead letter handling: which failures should retry?

Failure class decides whether a message goes to the dead letter queue or back for another try, because attempt count can't tell a poison message from a healthy one hit by an outage.

With a limit of 5 receives, a 2-minute database outage pushes every in-flight message through all 5 attempts. Each one lands in the dead letter queue even though it was fine.

A malformed message reaches the same limit on a healthy system. The count is identical and the right action is opposite, so only the error type separates them. A quarantine subsystem must define how it classifies failures before anything else.

| Failure class | Example | Right action |
|---|---|---|
| Transient | Database connection refused during a restart | Retry with backoff and jitter |
| Permanent (poison) | Payload fails schema parsing | Dead-letter at once, no retries |
| Business rule | Refund requested on an order that was never paid | Route to a review or compensating path |
| Duplicate | Order already marked shipped | Acknowledge and drop, the work is done |
| Ambiguous outcome | Timeout after the side effect may have run | Retry only behind an idempotency key |

The last two classes come from how queues redeliver.

When processing outlasts the visibility timeout and the consumer hasn't deleted the message, another consumer can receive it again. That second delivery is either a duplicate of finished work or a retry of work with an unknown result.

A consumer that charges a card and then times out before deleting the message can't tell whether the charge happened. A blind retry might bill the customer twice, and a dead-letter might leave the order unpaid.

Sending the same idempotency key with each attempt lets the payment side collapse repeats into one charge. The [payments platform design challenge](https://cogore.com/c/stripe-payments) is a related problem.

The classifier also needs a rule for errors it doesn't recognize. Treat them as transient with a low attempt cap, so a new poison type costs a few receives instead of an unbounded loop.

## How many retries before the dead letter queue, and what do they cost?

A retry budget is the number of receives you allow a message before it moves to the dead letter queue, and you can price it as extra consumer work and as waiting time.

Call the receive limit N.

Each poison message is received N times instead of once, so the extra work is arrival rate × poison share × (N − 1). Assume 100 msg/s arrive, 2% of them are poison, and N is 5.

```text
Arrivals:            100 msg/s
Poison share:        2%  ->  2 msg/s
maxReceiveCount:     5
Poison receives:     2 x 5 = 10 /s
Healthy receives:    98 /s
Total receives:      108 /s  (about 8% extra work)
```

Assume the fleet tops out at 110 receives/s. Then 108 receives/s leaves 2% headroom. At N = 3 the same traffic gives 98 + 6 = 104 receives/s, or 4% extra.

Waiting time follows the visibility timeout. While a failing attempt holds the message, it stays invisible until the timeout ends. Backoff can lengthen that wait, so each attempt costs roughly the longer of the two.

```text
worst-case time to DLQ ~ maxReceiveCount x max(visibility timeout, backoff delay)

Assume 30 s visibility timeout, 10 s backoff, N = 5:
5 x 30 s = 150 s
```

A handler that retries internally multiplies with queue redelivery. Three in-handler tries inside five receives make 15 attempts per poison message, so 2 msg/s of poison becomes 30 attempts/s. Add jitter to backoff so retries don't land in the same second.

A lower N shortens the wait and loses recoverable messages. At N = 3 a message moves after about 3 × 30 s = 90 s, so a 2-minute database outage dead-letters healthy messages that a retry would have delivered.

At N = 5 the budget spans 150 s and outlasts that outage, but poison messages add 8% extra receives instead of 4%.

Choose the smallest N that still delivers the share of recoverable failures you accept. Then check the extra-load line against consumer headroom.

## How do SQS, RabbitMQ and Kafka handle dead letters?

SQS moves a message to a separate dead letter queue after a receive limit, RabbitMQ republishes it to a dead letter exchange, and Kafka offers a dead letter topic only through Kafka Connect sink connectors.

| Broker | Native mechanism | Trigger | Notes |
| --- | --- | --- | --- |
| SQS | Redrive policy to a separate DLQ | Receive count passes maxReceiveCount | Redrive back to source |
| RabbitMQ | Dead letter exchange | Reject without requeue, TTL, length limit, delivery limit | x-death header records the history |
| Kafka | Kafka Connect sink DLQ topic | Record fails conversion or transformation | Other clients write it in application code |

SQS applies the receive limit through a redrive policy on the source queue.

SQS also documents a [dead-letter queue redrive](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-configure-dead-letter-queue-redrive.html) that sends messages back to the source queue.

RabbitMQ republishes dead-lettered messages to an exchange. Its [dead letter exchange docs](https://www.rabbitmq.com/docs/dlx) list the triggering events: a negative acknowledgment without requeue, per-message TTL expiry, a queue length limit and, for quorum queues, the delivery limit.

The same page describes an x-death header that records why and how often a message died. The [quorum queue docs](https://www.rabbitmq.com/docs/quorum-queues) cover the delivery limit under poison message handling.

Kafka's dead letter settings live in Kafka Connect.

A plain consumer gets none of this. Your code catches the failure, produces the record to a second topic and commits the offset.

The two models differ on replay. A work queue deletes a message when a consumer acknowledges it, so the DLQ holds the only copy to redrive. A log keeps records after they're read, so replay can mean rewinding offsets.

The comparison of [a work queue against a log](https://cogore.com/vs/work-queue-vs-log) runs that contrast on one case.

- SQS fits teams that want a retry limit and a DLQ set up with one policy.
- RabbitMQ fits when you need to route dead letters by reason and read the history in x-death.
- Kafka fits when records must stay replayable, and you accept writing the dead-letter path yourself or using Connect.

## What does dead-lettering do to message order?

Dead-lettering a message takes it out of line, so every later message for the same key runs without it. Order for that key breaks unless you pause consumption or the design tolerates the gap.

Two events arrive for one order. Event 1 sets the shipping address and fails, so it goes to the dead letter queue. Event 2 marks the order shipped and succeeds.

The order is now shipped with no address, and a later redrive of event 1 can overwrite newer state.

You have two choices:

- Skip: dead-letter the message and keep going. Throughput stays full, and order for that key is lost. On a log-style broker that tracks position per partition, skipping means moving the position past the failed record.
- Pause: stop consuming the key or partition until someone fixes the message or decides to drop it.

Pause when later messages depend on the failed one, as with ledger entries and state transitions. Skip when messages are independent or each carries full state, because the next message overwrites the gap.

Pausing costs capacity. A partition is read in order, so you can't hold back one key. Every key on that partition waits, and lag grows at the partition's arrival rate:

```text
lag after pause = arrival rate x pause time
drain time      = backlog / (capacity - arrival rate)

Assumed: 200 msg/s arrive, 250 msg/s capacity, 60 s pause
backlog    = 200 x 60 = 12,000 msg
drain time = 12,000 / (250 - 200) = 240 s
```

The drain time divides by spare capacity, so a 60 s pause on a partition with less spare capacity takes longer than 240 s to clear.

## How do you redrive a dead letter queue without a second outage?

You redrive a dead letter queue safely by treating the replay as a traffic burst against the dependency that already failed, and capping it below that dependency's spare capacity.

A quarantine subsystem must define a controlled redrive, next to failure classification and repair.

1. Fix the cause first. Redriving into the same bug or the same outage sends every message straight back to the dead letter queue. Success looks like a live queue with a normal error rate for at least one full retry budget.
2. Make the consumers idempotent. Redrive delivers a message a second time, and a message with an ambiguous outcome (a timeout after the write) may already have taken effect.
3. Sample a few messages. Replay 5 to 10 by hand and check the results in the downstream store. A sample that still fails means step 1 isn't done.
4. Replay at a bounded rate. Put a token bucket in your redrive job and size it to the downstream's spare capacity, not to the speed your consumers could reach.
5. Watch the downstream. Track its error rate and p99 while the replay runs, next to live traffic.
6. Stop on a threshold you set before starting. Pause the job if the downstream error rate or p99 passes its target, or if messages return to the dead letter queue at a rising rate.

Assume the downstream database answers 1,000 req/s and live traffic uses 900 req/s.

```text
headroom          = 1,000 - 900               = 100 req/s
unbounded redrive = 900 live + 400 replay     = 1,300 req/s on a part that answers 1,000
                    -> saturates, live traffic suffers
bounded redrive   = 50 req/s (half the headroom)
50,000 messages / 50 req/s                    = 1,000 s, about 17 min
```

The unbounded replay sends 300 req/s more than the database can answer, so queues grow and live requests slow down with the backlog. The bounded replay costs 17 minutes and leaves 50 req/s of margin for a live spike.

The [concept pages](https://cogore.com/learn) define the controls involved: backpressure tells a producer to slow down, a token bucket enforces the cap, and load shedding drops work when the cap is not enough. Run the redrive at the lowest priority, so live requests win when both compete.

If your broker ships a built-in redrive, check its documentation for rate controls before you start it. If it lists none, rate-limit in your own redrive job.

You can build this burst on an empty board in the [sandbox](https://cogore.com/sandbox) with a queue, a consumer and a database. Run the deterministic simulation with the consumer unbounded and watch the database part saturate, then cap the rate and run it again.

## How should system design queue dead letter handling monitor the DLQ?

A dead letter queue is monitored by alerting on depth, on the age of the oldest message and on arrival rate, by naming one owner, and by setting retention longer than that owner needs to respond. Without those, the queue only delays deletion until retention removes the messages.

1. Depth above zero for too long. Alert when depth stays above 0 for longer than a set time, such as 15 minutes. A blip during a deploy is noise, but a queue that never returns to 0 is a backlog nobody drains.
2. Age of the oldest message. Alert when that age passes a set share of retention, such as 50%. This is the alert that fires before data loss.
3. Arrival rate against the main queue's rate. If 1 msg/s of 100 msg/s lands in the DLQ, that's a trickle of poison messages. If 40 msg/s lands there, a release or a dependency is broken, and the fix is to stop the release.
4. A named owner team. One team and one on-call rotation receive the pages from the alerts above. A shared queue with no owner doesn't get a response.

Age beats depth because retention deletes by time. Assume a 14-day retention. A DLQ at depth 3 for 12 days has 2 days left before those 3 messages vanish, while a DLQ at depth 300 for 10 minutes has almost all of its retention left.

Retention also counts time spent before the move. [The Amazon SQS documentation](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-dead-letter-queues.html) states that "The expiration of a message is always based on its original enqueue timestamp."

It adds that "When a message is moved to a dead-letter queue, the enqueue timestamp is unchanged." Time spent in the source queue is therefore already spent.

So set DLQ retention longer than source retention plus response time. Assume a 4-day source retention and an owner who needs 3 days to respond over a weekend.

A message that moves just before the source clock ends has little DLQ time left, so the DLQ needs at least 4 + 3 = 7 days. Set it higher to leave margin.

## What should happen when a bad deploy sends most traffic to the DLQ?

When most messages fail after a deploy, the dead letter queue is hiding an outage, and the fix is to stop the release or trip a breaker instead of letting the queue absorb the damage.

A dead letter queue works for a few bad messages. At a high failure share, every failed message still costs one receive per attempt before it gets parked.

Assume 100 msg/s arrive, a schema change fails 60% of them, maxReceiveCount is 5, and the consumer finishes 150 req/s:

```text
failing:  100 x 0.60 = 60 msg/s, 5 receives each = 300 receives/s
healthy:  100 x 0.40 = 40 receives/s
total:    340 receives/s
capacity: 150 req/s
growth:   340 - 150 = 190 msg/s
```

The queue grows by 190 msg/s and the consumer saturates. Healthy messages wait behind retries, so their latency climbs too.

Set a trigger on the share of traffic that dead-letters. If the DLQ arrival rate passes 5% of throughput (5 msg/s at 100 msg/s), page a human and halt the rollout.

A [bounded queue](https://cogore.com/learn/bounded-queue) follows the same logic. It rejects early instead of holding work the consumer can't finish, so the producer learns about the problem in seconds.

Then pick the response that matches the cause:

- If the cause is known, such as the new release or schema, roll back the release.
- If the cause is a failing dependency, open a circuit breaker so the consumer stops pulling.

In both cases the messages stay in the main queue, where retention still protects them. They don't burn receive counts, and they can be processed once the fix is in.

The [level map](https://cogore.com/map) shows the Queue world (async work, messaging and streams) and the Guard world (timeouts, retries, breakers and recovery).

## Frequently asked questions

### What is dead letter handling in a message queue?

Dead letter handling is the set of decisions for messages a consumer keeps failing, made in this order: classify the failure, cap attempts, park failed messages in a separate queue with an owner, and redrive at a bounded rate. The cap keeps one bad message from tying up workers.

### What is a good maxReceiveCount?

Derive it from your own numbers. Each poison message costs N receives of worker time, and a low N dead-letters messages that a retry would have saved. Pick the smallest N that still delivers the recoverable failures you need, then confirm your workers absorb its extra load.

### Does Kafka have a dead letter queue?

Kafka Connect has one for sink connectors, and plain consumers build their own. A consumer application publishes the failed record to a separate topic after its retry limit, then commits the offset.

### Should I redrive automatically?

Only behind three guards: a rate limit below the dependency's spare capacity, idempotent consumers so replays don't repeat side effects, and a stop condition that halts the replay when failures return. Without them, a bulk replay hits a part that already struggled.

## System design queue dead letter handling checklist

Write these five decisions down before the incident, for each queue that matters:

- Which failure classes retry, which go straight to the dead letter queue, and which are acknowledged as duplicates.
- maxReceiveCount, the extra load it adds per bad message, and backoff with jitter.
- For ordered keys, whether to skip the failed message or pause the key.
- One named DLQ owner, alerts on depth and on the age of the oldest message, and retention longer than that owner's response time.
- A replay rate, a stop condition, and the failure rate that halts a release.

Then work through them on a schedule:

- Today, write down the failure classes for your busiest queue.
- This week, compute the extra load and the worst-case time to the DLQ.
- This month, rehearse a redrive against a staging dependency.

To practice capacity arithmetic on a board, [play level 1](https://cogore.com/play/signal-01).

## Sources

[Configure dead-letter queue redrive in Amazon SQS](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-configure-dead-letter-queue-redrive.html) · [Dead Letter Exchanges | RabbitMQ](https://www.rabbitmq.com/docs/dlx) · [Quorum Queues | RabbitMQ](https://www.rabbitmq.com/docs/quorum-queues) · [Using dead-letter queues in Amazon SQS](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-dead-letter-queues.html)

Facts checked on 6 November 2026 against 4 sources.
