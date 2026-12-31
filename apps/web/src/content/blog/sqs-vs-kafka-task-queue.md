---
description: SQS vs Kafka for a task queue? Pick SQS for per-task retry and short delays, Kafka for replay and several consumer groups. Compare failure handling and sizing.
faq:
  - answer: "Neither one guarantees that an email or charge happens only once. FIFO deduplicates retried sends for 5 minutes, but an undeleted task returns after its visibility timeout. Kafka's transactions don't automatically cover outside systems. Give each external action an idempotency key."
    question: Do SQS FIFO or Kafka transactions run tasks exactly once?
  - answer: "A tenant with a large backlog on a standard queue can make everyone else wait. SQS fair queues reduce that delay when producers set a MessageGroupId for each tenant, such as a customer ID. Fair queues don't add capacity, so size your consumers too."
    question: Can one noisy tenant delay others on SQS?
  - answer: A new cluster on Apache Kafka 4.0 or later runs without ZooKeeper. KRaft controllers manage the cluster metadata instead. If your setup runbook still starts a ZooKeeper ensemble, replace those steps, and check which Kafka version your managed provider runs.
    question: Does a new Kafka cluster need ZooKeeper?
image: /blog/sqs-vs-kafka-task-queue/featured-1c36ba638bb1.webp
image_alt: "Illustration for SQS vs Kafka for a task queue: Which one fits?"
publishDate: "2026-12-31"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/sqs-vs-kafka-task-queue#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\",\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q4033880\",\"@type\":\"Thing\",\"description\":\"service offered by Amazon Web Services\",\"name\":\"Amazon Simple Queue Service\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_Simple_Queue_Service\",\"https://www.wikidata.org/wiki/Q4033880\",\"https://www.google.com/search?kgmid=/m/02rsnml\"]}],\"datePublished\":\"2026-12-31\",\"description\":\"SQS vs Kafka for a task queue? Pick SQS for per-task retry and short delays, Kafka for replay and several consumer groups. Compare failure handling and sizing.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Neither one guarantees that an email or charge happens only once. FIFO deduplicates retried sends for 5 minutes, but an undeleted task returns after its visibility timeout. Kafka's transactions don't automatically cover outside systems. Give each external action an idempotency key.\"},\"name\":\"Do SQS FIFO or Kafka transactions run tasks exactly once?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A tenant with a large backlog on a standard queue can make everyone else wait. SQS fair queues reduce that delay when producers set a MessageGroupId for each tenant, such as a customer ID. Fair queues don't add capacity, so size your consumers too.\"},\"name\":\"Can one noisy tenant delay others on SQS?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A new cluster on Apache Kafka 4.0 or later runs without ZooKeeper. KRaft controllers manage the cluster metadata instead. If your setup runbook still starts a ZooKeeper ensemble, replace those steps, and check which Kafka version your managed provider runs.\"},\"name\":\"Does a new Kafka cluster need ZooKeeper?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q22908871\",\"@type\":\"Thing\",\"description\":\"cloud-based service\",\"name\":\"Amazon Simple Notification Service\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_Simple_Notification_Service\",\"https://www.wikidata.org/wiki/Q22908871\",\"https://www.google.com/search?kgmid=/g/11clw70lbd\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q3958022\",\"@type\":\"Thing\",\"description\":\"cloud computing model\",\"name\":\"Serverless computing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Serverless_computing\",\"https://www.wikidata.org/wiki/Q3958022\",\"https://www.google.com/search?kgmid=/g/11c0q_754d\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q456157\",\"@type\":\"Organization\",\"description\":\"subsidiary of Amazon that provides on-demand cloud computing platforms on a metered pay-as-you-go basis\",\"name\":\"Amazon Web Services\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_Web_Services\",\"https://www.wikidata.org/wiki/Q456157\",\"https://www.google.com/search?kgmid=/m/05nrgx\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q368988\",\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]}],\"name\":\"SQS vs Kafka for a task queue: Which one fits?\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/DYDmPTj3C3SaUBhbvSl27p0pmTxwuQQA.webp\"},\"url\":\"https://cogore.com/blog/sqs-vs-kafka-task-queue\"},{\"@id\":\"https://cogore.com/blog/sqs-vs-kafka-task-queue#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\"},{\"@id\":\"https://www.wikidata.org/wiki/Q4033880\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"KIP-932: Queues for Kafka (Apache Kafka)\",\"url\":\"https://cwiki.apache.org/confluence/display/KAFKA/KIP-932%3A+Queues+for+Kafka\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL documentation: SELECT\",\"url\":\"https://www.postgresql.org/docs/current/sql-select.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Apache Kafka introduction\",\"url\":\"https://kafka.apache.org/intro\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon SQS visibility timeout\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-visibility-timeout.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon SQS standard queues\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/standard-queues.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Common Amazon SNS scenarios\",\"url\":\"https://docs.aws.amazon.com/sns/latest/dg/sns-common-scenarios.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon SQS message quotas\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/quotas-messages.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon SQS delay queues\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-delay-queues.html\"},{\"@type\":\"CreativeWork\",\"name\":\"KafkaConsumer (Apache Kafka 3.9 Javadoc)\",\"url\":\"https://kafka.apache.org/39/javadoc/org/apache/kafka/clients/consumer/KafkaConsumer.html\"},{\"@type\":\"CreativeWork\",\"name\":\"SetQueueAttributes, Amazon SQS API Reference\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/APIReference/API_SetQueueAttributes.html\"},{\"@type\":\"CreativeWork\",\"name\":\"ChangeMessageVisibility, Amazon SQS API Reference\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/APIReference/API_ChangeMessageVisibility.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Using the message group ID (Amazon SQS Developer Guide)\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/using-messagegroupid-property.html\"},{\"@type\":\"CreativeWork\",\"name\":\"KafkaShareConsumer (Apache Kafka 4.2 API)\",\"url\":\"https://kafka.apache.org/42/javadoc/org/apache/kafka/clients/consumer/KafkaShareConsumer.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon SQS message timers\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-message-timers.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Apache Kafka 4.2.0 Release Announcement\",\"url\":\"https://kafka.apache.org/blog/2026/02/17/apache-kafka-4.2.0-release-announcement/\"},{\"@type\":\"CreativeWork\",\"name\":\"Apache Kafka 4.2 Broker Configs\",\"url\":\"https://kafka.apache.org/42/configuration/broker-configs/\"},{\"@type\":\"CreativeWork\",\"name\":\"KIP-1191: Dead-letter queues for share groups\",\"url\":\"https://cwiki.apache.org/confluence/display/KAFKA/KIP-1191%3A+Dead-letter+queues+for+share+groups\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon SQS Pricing\",\"url\":\"https://aws.amazon.com/sqs/pricing/\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon MSK Pricing\",\"url\":\"https://aws.amazon.com/msk/pricing/\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Routine Vacuuming\",\"url\":\"https://www.postgresql.org/docs/current/routine-vacuuming.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon SQS short and long polling\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-short-and-long-polling.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Apache Kafka 4.0.0 Release Announcement\",\"url\":\"https://kafka.apache.org/blog/2025/03/18/apache-kafka-4.0.0-release-announcement/\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon SQS fair queues\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-fair-queues.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Exactly-once processing in Amazon SQS\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/FIFO-queues-exactly-once-processing.html\"}],\"dateModified\":\"2026-12-31\",\"datePublished\":\"2026-12-31\",\"description\":\"SQS vs Kafka for a task queue? Pick SQS for per-task retry and short delays, Kafka for replay and several consumer groups. Compare failure handling and sizing.\",\"headline\":\"SQS vs Kafka for a task queue: Which one fits?\",\"image\":\"https://api.birchseek.com/m/DYDmPTj3C3SaUBhbvSl27p0pmTxwuQQA.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/sqs-vs-kafka-task-queue#webpage\"},\"keywords\":[\"sqs vs kafka for task queue\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/sqs-vs-kafka-task-queue#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q22908871\"},{\"@id\":\"https://www.wikidata.org/wiki/Q3958022\"},{\"@id\":\"https://www.wikidata.org/wiki/Q456157\"},{\"@id\":\"https://www.wikidata.org/wiki/Q368988\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2078},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"email\":\"contact@cogore.com\",\"image\":{\"@id\":\"https://cogore.com/#logo\"},\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]}],\"legalName\":\"Internet Technology Services LLC\",\"logo\":{\"@id\":\"https://cogore.com/#logo\",\"@type\":\"ImageObject\",\"contentUrl\":\"https://cogore.com/icons/chip-512.png\",\"url\":\"https://cogore.com/icons/chip-512.png\"},\"name\":\"Cogore\",\"sameAs\":[\"https://github.com/zhom/cogore\"],\"url\":\"https://cogore.com/\"}]}"
tags:
  - amazon sqs
  - apache kafka
  - task queues
  - system design
  - share groups
  - postgres
title: "SQS vs Kafka for a task queue: Which one fits?"
---

For SQS vs Kafka for task queue work, pick Amazon SQS when each task needs its own retry, short delay or dead-letter handling, and pick Kafka when you need replay or several independent readers.

The question of SQS vs Kafka for task queue design usually starts with background jobs: emails to send, images to resize, webhooks to deliver. One worker should do each job, which is then removed or marked done.

The hard part comes when a job is slow, fails or runs twice. Trace those three cases and you'll be able to choose a queue, size it and defend the choice.

> **Key Takeaways**
> - [Kafka share groups](https://cwiki.apache.org/confluence/display/KAFKA/KIP-932%3A+Queues+for+Kafka) let consumers outnumber partitions, but records can arrive out of order, especially on redelivery.
> - A Postgres table read with [`FOR UPDATE SKIP LOCKED`](https://www.postgresql.org/docs/current/sql-select.html) can be enough when your database has spare capacity.

## SQS vs Kafka for task queue requirements: which one fits?

SQS fits a task queue that needs per-task retry and short delays, while a Kafka consumer group fits one that needs replay or several independent readers.

| Requirement | SQS | Kafka consumer group |
| --- | --- | --- |
| Per-task retry | Delete or redeliver each message | Offset per partition |
| Task duration spread | Workers take messages independently | Slow record can stall its partition |
| Delay | Up to 900 s | Store a due time |
| Independent readers | One queue each | Groups share a topic |
| Retention | Up to 14 days | Set per topic |
| Priority | Separate queues | Separate topics |

The SQS Developer Guide says that if your consumer doesn't delete a message before the visibility timeout ends, [the message becomes visible again](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-visibility-timeout.html).

SQS suits jobs whose run times vary widely, because workers take messages independently.

SQS standard queues offer [best-effort ordering](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/standard-queues.html), and FIFO queues keep order within a [message group](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/using-messagegroupid-property.html).

Kafka guarantees that consumers [read a partition in write order](https://kafka.apache.org/intro). Choose it when you need ordering by partition key.

AWS sets retention at [4 days by default and 14 days at most](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/quotas-messages.html), and caps a message at 1 MiB. Kafka lets you set retention per topic.

Long delays need a workaround in SQS. The [SQS maximum delay is 15 minutes](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-delay-queues.html), or 900 s. If a reminder email must go out 1 hour after signup, store the due time in your database and have a scheduler enqueue the task when it's due.

For several readers, Amazon SNS can [copy one published message to multiple endpoints](https://docs.aws.amazon.com/sns/latest/dg/sns-common-scenarios.html), including several SQS queues. For urgent work, create a separate queue and have workers poll that one first.

Cogore runs both models on the same case in its [work queue vs log comparison](https://cogore.com/vs/work-queue-vs-log).

## SQS vs Kafka for task queue failures: what happens to a failed task?

SQS and a classic Kafka consumer group both run a failed task again: SQS redelivers the undeleted message, while Kafka resumes from the last committed offset.

**SQS path**

1. A worker receives the task. SQS hides it for the visibility timeout, a countdown during which other workers shouldn't see it.
2. The worker crashes before deleting the message.
3. The timeout expires, and another worker receives the task.
4. Success ends with a delete. For repeated failures, the [SQS API reference](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/APIReference/API_SetQueueAttributes.html) says: "When the ReceiveCount for a message exceeds the maxReceiveCount for a queue, Amazon SQS moves the message to the dead-letter-queue."

**Kafka path**

1. A consumer polls a record and processes it.
2. It crashes before committing the offset, its saved position in the partition.
3. A consumer resumes from the last commit. [Kafka's Java client documentation](https://kafka.apache.org/39/javadoc/org/apache/kafka/clients/consumer/KafkaConsumer.html) says "each record will likely be delivered one time but in failure cases could be duplicated".
4. A record that always fails blocks its partition until your code skips it or publishes it to your own [dead-letter topic](https://cogore.com/blog/queue-dead-letter-handling) and commits past it.

A slow Kafka consumer can also lose its work. If it doesn't call `poll` within `max.poll.interval.ms`, it leaves the group so another consumer can take its partitions.

Slow tasks cause duplicates in SQS too. Assume 50 video resize tasks arrive per second, you run 125 worker slots, and a downstream slowdown stretches each task from 2 s to 45 s:

```text
00:00  normal:  125 slots / 2 s  = 62.5 tasks/s
00:01  downstream API slows
       slow:    125 slots / 45 s = 2.8 tasks/s
       backlog: 50 - 2.8 = about 47 tasks/s
00:31  first slow tasks reappear after 30 s
```

The worker slots saturate. Duplicates take slots from new work, and a poison message (one that fails every time) keeps returning.

The tasks reappear because they outlast the timeout. AWS's [`ChangeMessageVisibility` reference](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/APIReference/API_ChangeMessageVisibility.html) says "The default visibility timeout for a message is 30 seconds", with a 12-hour maximum. Call that action as a heartbeat to extend the timeout while a job is still running.

Heartbeats prevent timeout duplicates, but capacity stays at 2.8 tasks/s until the API recovers. To limit the damage:

- Cap retries.
- Add exponential backoff with jitter (random spread between attempts).
- Move exhausted tasks to a dead-letter queue.

Make every task idempotent, meaning a second run has no extra effect. For example, store an idempotency key such as the video ID plus output size, and make the write reject repeats. Cogore's [system design concept pages](https://cogore.com/learn) cover idempotency and backpressure.

## How many workers or partitions does your task load need?

A task load of 50 tasks per second at 2 seconds each needs about 125 worker slots, and a classic Kafka consumer group processing sequentially needs at least 125 partitions to use them.

A slot is room for one task in progress. The arrival rate and duration are assumed figures, and the 80% busy target leaves spare capacity for recovery.

```text
Assumed arrival rate:   50 tasks/s
Assumed task duration:  2 s
Busy slots:             50 x 2    = 100
Slots at 80% busy:      100 / 0.8 = 125
Capacity:               125 / 2   = 62.5 tasks/s
Spare capacity:         62.5 - 50 = 12.5 tasks/s
```

With an SQS standard queue, you add competing workers to the same queue. A received message [becomes temporarily invisible to other consumers](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-visibility-timeout.html), so the others pick up different work.

Partitions cap a classic consumer group. With 100 partitions, 25 of your 125 consumers sit idle.

If a consumer works through its partition in order, one 60-second task holds back every record behind it. SQS FIFO queues have a similar limit: messages in one message group are [processed one by one](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/using-messagegroupid-property.html).

Now assume every worker stops for 10 minutes while tasks keep arriving:

```text
Backlog:     50 tasks/s x 600 s = 30,000 tasks
Drain time:  30,000 / 12.5      = 2,400 s (40 min)
```

With only 100 slots, spare capacity is zero and the backlog never drains.

Retention sets the deadline for draining it, because a task still waiting when its data is removed is lost. SQS [keeps a message for 4 days by default](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/quotas-messages.html), configurable from 60 seconds to 14 days.

You can also cap the backlog with a [bounded queue](https://cogore.com/learn/bounded-queue) or slow the producers, which is called backpressure. The math for [what happens when a queue fills up](https://cogore.com/blog/queue-fills-up) covers both the backlog and the wait. To try capacity limits on a live board, [open the level map](https://cogore.com/map).

## Do share groups make Kafka a work queue?

Kafka share groups do make Kafka a work queue for handing out tasks: several consumers can work through the same partition and acknowledge each record on its own.

An unfinished record can be delivered again. You give up reliable processing order, and your broker and client need to support the feature.

The [Apache Kafka 4.2.0 release announcement](https://kafka.apache.org/blog/2026/02/17/apache-kafka-4.2.0-release-announcement/) calls share groups production-ready. If you use a managed Kafka service, confirm that it offers them on your cluster.

[KIP-932](https://cwiki.apache.org/confluence/display/KAFKA/KIP-932%3A+Queues+for+Kafka), the Kafka design proposal, says the number of consumers in a share group can exceed the number of partitions. With 6 partitions, you could run 20 workers.

A worker takes a record under a temporary lock. The [KafkaShareConsumer documentation](https://kafka.apache.org/42/javadoc/org/apache/kafka/clients/consumer/KafkaShareConsumer.html) says that "by default, the lock duration is 30 seconds." The worker can then:

- Accept the record after success.
- Release it for another attempt.
- Reject a record it can't process.
- Renew the lock for a longer task, an option added in 4.2.

If a worker crashes, the lock expires and another worker can receive the task. The broker setting `group.share.delivery.count.limit` [caps delivery attempts](https://kafka.apache.org/42/configuration/broker-configs/), with a default of 5.

Redelivery changes the order. If record 10 fails while record 11 succeeds, record 10 finishes later, so keep order-dependent tasks out of this design.

SQS still has two documented conveniences for task queues. Standard queues support [per-message delays](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-message-timers.html) of up to 15 minutes, and SQS has [built-in dead-letter queue support](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-dead-letter-queues.html).

Kafka 4.2 has no built-in dead-letter queue for share groups. [KIP-1191](https://cwiki.apache.org/confluence/display/KAFKA/KIP-1191%3A+Dead-letter+queues+for+share+groups) is the separate proposal for one. On 4.2, have your worker write a failed task to another topic before rejecting it, and monitor for tasks that exhaust their attempts through crashes.

## What will the queue cost you, and is a Postgres table enough?

Your queue bill arrives as SQS requests, Kafka capacity or database work, and a Postgres table is enough when you already run Postgres, must enqueue with the data change, and have database headroom.

| Criterion | SQS | Amazon MSK | Postgres table |
| --- | --- | --- | --- |
| You pay or consume | Requests | Capacity and usage | Writes, polls, vacuum |
| Fits | Per-task retry | Replay | Same-transaction enqueue |
| Breaks or strains | Request-heavy traffic | Idle provisioned brokers | Low database headroom |

At an assumed 50 tasks/s for 30 days, you get 129.6 million tasks. One send, receive and delete each makes 388.8 million requests.

The [Amazon SQS pricing page](https://aws.amazon.com/sqs/pricing/) says "Every Amazon SQS action counts as a request", including empty receives. Each 64 KB payload chunk bills as one request. [Long polling reduces empty responses](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-short-and-long-polling.html).

[Amazon MSK pricing](https://aws.amazon.com/msk/pricing/) charges provisioned clusters for broker instance hours and storage. Serverless adds up cluster hours, partition hours and data written and read.

For a Postgres queue, each worker locks one task row and skips rows that other workers hold. PostgreSQL says [`SKIP LOCKED` gives an inconsistent view](https://www.postgresql.org/docs/current/sql-select.html) but can suit queue-like tables.

```sql
BEGIN;
SELECT id, payload FROM tasks
ORDER BY id
LIMIT 1
FOR UPDATE SKIP LOCKED;
-- Run the task, then delete the returned id
DELETE FROM tasks WHERE id = $1;
COMMIT;
```

This holds a connection and transaction while the task runs. Committing a claim `UPDATE` first releases them, but you must reclaim abandoned tasks. Updates and deletes leave [dead row versions for vacuum](https://www.postgresql.org/docs/current/routine-vacuuming.html), and idle workers still poll. Keep this design for modest, transactional work.

## Frequently asked questions

### Do SQS FIFO or Kafka transactions run tasks exactly once?

Neither guarantees that an email or charge happens only once. [FIFO deduplicates retried sends](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/FIFO-queues-exactly-once-processing.html) for 5 minutes, but an undeleted task returns after its [visibility timeout](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-visibility-timeout.html).

Give each external action an idempotency key.

### Can one noisy tenant delay others on SQS?

A tenant with a large backlog on a standard queue can make everyone else wait. [SQS fair queues](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-fair-queues.html) reduce that delay when producers set a `MessageGroupId` for each tenant, such as a customer ID. Fair queues don't add capacity, so size your consumers too.

### Does a new Kafka cluster need ZooKeeper?

A new cluster on [Apache Kafka 4.0 or later](https://kafka.apache.org/blog/2025/03/18/apache-kafka-4.0.0-release-announcement/) runs without ZooKeeper. KRaft controllers manage the cluster metadata instead. If your setup runbook still starts a ZooKeeper ensemble, replace those steps, and check which Kafka version your managed provider runs.

## Test your queue sizing under load

Before you settle SQS vs Kafka for task queue work, write down:

- Your arrival rate
- Your task duration
- The longest wait you can accept
- The number of independent readers

Then pick the system and size its workers or partitions. If RabbitMQ is also on your list, compare [Kafka and RabbitMQ as a first choice](https://cogore.com/blog/kafka-rabbitmq-beginners).

Next, practice queue sizing and failure on a simulated board. [Play level 1 of Cogore](https://cogore.com/play/signal-01) to start. Cogore's simulator doesn't reproduce SQS or Kafka exactly.

Once you finish the core path, find the Queue world on the [Cogore level map](https://cogore.com/map) for async work, messaging and streams.

## Sources

[KIP-932: Queues for Kafka (Apache Kafka)](https://cwiki.apache.org/confluence/display/KAFKA/KIP-932%3A+Queues+for+Kafka) · [PostgreSQL documentation: SELECT](https://www.postgresql.org/docs/current/sql-select.html) · [Apache Kafka introduction](https://kafka.apache.org/intro) · [Amazon SQS visibility timeout](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-visibility-timeout.html) · [Amazon SQS message quotas](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/quotas-messages.html) · [KafkaConsumer (Apache Kafka 3.9 Javadoc)](https://kafka.apache.org/39/javadoc/org/apache/kafka/clients/consumer/KafkaConsumer.html) · [Apache Kafka 4.2.0 Release Announcement](https://kafka.apache.org/blog/2026/02/17/apache-kafka-4.2.0-release-announcement/) · [Amazon SQS Pricing](https://aws.amazon.com/sqs/pricing/). Every other source is linked where the article cites it.

Facts checked on 28 December 2026 against 24 sources.
