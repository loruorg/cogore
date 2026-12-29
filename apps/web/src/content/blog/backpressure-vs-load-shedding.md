---
description: "System design backpressure vs load shedding: use backpressure if you can slow the source, shedding if you can't. Learn to size a bounded queue and set retries."
faq:
  - answer: Backpressure slows the source, so all work is kept and waits longer. Load shedding rejects some work so admitted requests stay inside the latency target. Use backpressure when you can slow the source, such as a queue consumer or a TCP sender. Use shedding for public web traffic. Most systems need both.
    question: What is the difference between backpressure and load shedding?
  - answer: "Kafka does support it: consumers pull records, so they set their own pace, and pause() and resume() stop and restart fetching from chosen partitions. Keep calling poll() while paused. If the gap between polls exceeds max.poll.interval.ms, the consumer is considered failed and the group rebalances."
    question: Does Kafka implement backpressure?
  - answer: Return 503 when the server is overloaded and 429 when one client exceeded its own limit. RFC 6585 defines 429 as the user sending too many requests in a given amount of time. RFC 9110 defines 503 as the server being unable to handle the request because of temporary overload.
    question: Should I return 429 or 503 when shedding?
  - answer: An unbounded queue is bad because wait equals queue depth divided by throughput, so depth is latency. At 1,000 req/s, 5,000 queued requests mean the next arrival waits 5 s, which can pass the client timeout. The server keeps answering after the client has stopped listening. A bounded queue caps the wait.
    question: Why is an unbounded queue bad?
image: /blog/backpressure-vs-load-shedding/featured-80fdae783a86.webp
image_alt: Illustration for System design backpressure vs load shedding
publishDate: "2026-10-31"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/backpressure-vs-load-shedding#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q320170\",\"@type\":\"Thing\",\"description\":\"force opposing the flow of fluid through pipes\",\"name\":\"Back pressure\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Back_pressure\",\"https://www.wikidata.org/wiki/Q320170\",\"https://www.google.com/search?kgmid=/m/09x4fb\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q22342969\",\"@type\":\"Thing\",\"name\":\"Reactive Streams\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Reactive_Streams\",\"https://www.wikidata.org/wiki/Q22342969\",\"https://www.google.com/search?kgmid=/g/11bxfgp2j9\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8777\",\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-10-31\",\"description\":\"System design backpressure vs load shedding: use backpressure if you can slow the source, shedding if you can't. Learn to size a bounded queue and set retries.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Backpressure slows the source, so all work is kept and waits longer. Load shedding rejects some work so admitted requests stay inside the latency target. Use backpressure when you can slow the source, such as a queue consumer or a TCP sender. Use shedding for public web traffic. Most systems need both.\"},\"name\":\"What is the difference between backpressure and load shedding?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Kafka does support it: consumers pull records, so they set their own pace, and pause() and resume() stop and restart fetching from chosen partitions. Keep calling poll() while paused. If the gap between polls exceeds max.poll.interval.ms, the consumer is considered failed and the group rebalances.\"},\"name\":\"Does Kafka implement backpressure?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Return 503 when the server is overloaded and 429 when one client exceeded its own limit. RFC 6585 defines 429 as the user sending too many requests in a given amount of time. RFC 9110 defines 503 as the server being unable to handle the request because of temporary overload.\"},\"name\":\"Should I return 429 or 503 when shedding?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"An unbounded queue is bad because wait equals queue depth divided by throughput, so depth is latency. At 1,000 req/s, 5,000 queued requests mean the next arrival waits 5 s, which can pass the client timeout. The server keeps answering after the client has stopped listening. A bounded queue caps the wait.\"},\"name\":\"Why is an unbounded queue bad?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8803\",\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\",\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q612457\",\"@type\":\"Thing\",\"description\":\"management of data rate\",\"name\":\"Flow control\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Flow_control_(data)\",\"https://www.wikidata.org/wiki/Q612457\",\"https://www.google.com/search?kgmid=/m/05h69h\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1383412\",\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q121366924\",\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q617388\",\"@type\":\"Thing\",\"description\":\"theorem in queueing theory\",\"name\":\"Little's law\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Little%27s_law\",\"https://www.wikidata.org/wiki/Q617388\",\"https://www.google.com/search?kgmid=/m/01980v\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1172393\",\"@type\":\"Thing\",\"description\":\"application-level throughput of a network\",\"name\":\"Goodput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Goodput\",\"https://www.wikidata.org/wiki/Q1172393\",\"https://www.google.com/search?kgmid=/m/0dtqk1\"]}],\"name\":\"System design backpressure vs load shedding\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/H2K10HECJSxrjExCrHnEbpGGBYeidcEB.webp\"},\"url\":\"https://cogore.com/blog/backpressure-vs-load-shedding\"},{\"@id\":\"https://cogore.com/blog/backpressure-vs-load-shedding#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q320170\"},{\"@id\":\"https://www.wikidata.org/wiki/Q22342969\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8777\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"RFC 9110: HTTP Semantics\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9110\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 6585: Additional HTTP Status Codes\",\"url\":\"https://www.rfc-editor.org/rfc/rfc6585\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 8289: Controlled Delay Active Queue Management\",\"url\":\"https://www.rfc-editor.org/rfc/rfc8289\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9113: HTTP/2\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9113.html\"},{\"@type\":\"CreativeWork\",\"name\":\"KafkaConsumer Javadoc\",\"url\":\"https://kafka.apache.org/36/javadoc/org/apache/kafka/clients/consumer/KafkaConsumer.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Reactive Streams specification\",\"url\":\"https://github.com/reactive-streams/reactive-streams-jvm/blob/v1.0.4/README.md\"},{\"@type\":\"CreativeWork\",\"name\":\"Resilience4j Bulkhead\",\"url\":\"https://resilience4j.readme.io/docs/bulkhead\"},{\"@type\":\"CreativeWork\",\"name\":\"Netflix/Hystrix README\",\"url\":\"https://github.com/Netflix/Hystrix\"},{\"@type\":\"CreativeWork\",\"name\":\"Adaptive Concurrency, Envoy documentation\",\"url\":\"https://www.envoyproxy.io/docs/envoy/latest/configuration/http/http_filters/adaptive_concurrency_filter\"},{\"@type\":\"CreativeWork\",\"name\":\"Timeouts, retries, and backoff with jitter\",\"url\":\"https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/\"},{\"@type\":\"CreativeWork\",\"name\":\"Handling Overload, Site Reliability Engineering\",\"url\":\"https://sre.google/sre-book/handling-overload/\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-10-31\",\"description\":\"System design backpressure vs load shedding: use backpressure if you can slow the source, shedding if you can't. Learn to size a bounded queue and set retries.\",\"headline\":\"System design backpressure vs load shedding\",\"image\":\"https://api.birchseek.com/m/H2K10HECJSxrjExCrHnEbpGGBYeidcEB.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/backpressure-vs-load-shedding#webpage\"},\"keywords\":[\"system design backpressure vs load shedding\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/backpressure-vs-load-shedding#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8803\"},{\"@id\":\"https://www.wikidata.org/wiki/Q16235208\"},{\"@id\":\"https://www.wikidata.org/wiki/Q612457\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1383412\"},{\"@id\":\"https://www.wikidata.org/wiki/Q121366924\"},{\"@id\":\"https://www.wikidata.org/wiki/Q617388\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1172393\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2755},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - system design
  - backpressure
  - load shedding
  - bounded queues
  - retries
  - kafka
title: System design backpressure vs load shedding
updatedDate: "2026-12-27"
---

**The system design backpressure vs load shedding choice comes down to whether you can slow the source. If you can, use backpressure: work waits and nothing is dropped. If you can't, use load shedding: reject the excess early so admitted work stays inside the latency target, and give either design a bounded queue, because an unbounded queue turns overload into timeouts.**

The system design backpressure vs load shedding problem shows up when a part receives twice the traffic it can answer. Every part still reports healthy throughput, yet p99 is measured in seconds.

After reading, you can pick a design with one question, bound a queue from a latency target, choose the signal that triggers [load shedding](https://cogore.com/learn/load-shedding), and set client retry rules so a rejection doesn't grow into a storm.

> **Key Takeaways**
> - Max queue depth = service rate × wait budget: 1,000 req/s and a 200 ms wait budget allow 200 queued requests.
> - Throughput can stay flat while goodput falls to 0 once queue wait passes the client timeout.
> - Use pause() and resume().
> - 429 ([RFC 6585](https://www.rfc-editor.org/rfc/rfc6585)) means too many requests; 503 ([RFC 9110](https://www.rfc-editor.org/rfc/rfc9110)) means overload. Give 503 clients capped, jittered retries.

## What happens when 2,000 req/s reach a part that answers 1,000?

An unbounded queue in front of a part that answers 1,000 req/s turns 2,000 req/s of arrivals into a wait that grows every second, until almost every answer reaches a client that has already left.

![Illustration for What happens when 2,000 req/s reach a part that answers 1,000?](/blog/backpressure-vs-load-shedding/image-1-1a48f4a3dced.webp)

The queue grows by the gap between arrivals and service.

A new arrival waits depth divided by the rate at which the part drains the queue.

```text
arrival rate           = 2,000 req/s
service rate (limit)   = 1,000 req/s
queue growth           = 2,000 - 1,000 = 1,000 req/s

at t = 10 s:
  depth                = 1,000 req/s x 10 s = 10,000 requests
  wait, new arrival    = 10,000 / 1,000 req/s = 10 s

assumed client timeout = 2 s (illustrative)
  depth at 2 s of wait = 1,000 req/s x 2 s = 2,000 requests
  reached at           = 2,000 / 1,000 req/s = 2 s

after t = 2 s, every new arrival waits more than 2 s
from about t = 4 s, the part serves only those late arrivals:
  throughput           = 1,000 req/s
  goodput              = about 0 req/s
```

**Throughput** is all completed work per second. **Goodput** is the useful part of it: responses that reach a client still waiting.

The part never idles, so throughput stays flat at 1,000 req/s. Goodput drops to near 0 because each answer lands after the 2 s timeout.

Goodput collapses long before throughput declines, because the part still does work for callers that have left.

Nothing crashes and no error shows up, so it's easy to miss. CPU graphs look busy, the part reports healthy throughput, and every client sees a timeout.

A different timeout moves the cliff: a 5 s timeout puts it at a depth of 5,000 requests.

Wait is the only lever. A queue capped at 200 requests caps the wait at 200 / 1,000 req/s = 0.2 s, but then the other 1,000 req/s need somewhere to go.

## System design backpressure vs load shedding: how do you size the queue?

A bounded queue is sized by multiplying the service rate of the part that limits flow by the wait you can afford once service time is subtracted.

```text
service rate    = concurrency / service time
                = 20 workers / 0.020 s = 1,000 req/s

max queue depth = service rate x (latency target - service time)
                = 1,000 req/s x (0.200 s - 0.020 s)
                = 180 requests
```

Use the rate of the real bottleneck, not the front door. If the limiting part is a pool of 20 workers that each take 20 ms per request, it answers 1,000 req/s, and that number goes into the formula.

At 180 queued requests, the next arrival hits the cap. With [backpressure](https://cogore.com/learn/backpressure), the producer blocks until a slot frees. With [load shedding](https://cogore.com/learn/load-shedding), the server rejects the newest or the lowest-priority request at once.

A deeper queue doesn't help. At 1,000 req/s, a queue of 1,000 means a 1 s wait for the last request in line.

With a 200 ms client timeout, that request moves from "rejected now" to "answered after the client left", and the part still spends 20 ms of work on it.

A fixed depth goes stale when the service rate changes. CoDel avoids this by measuring sojourn time, the time a request spends in the queue, instead of queue length. [RFC 8289](https://www.rfc-editor.org/rfc/rfc8289) defines two parameters: a target of 5 ms and an interval of 100 ms.

Those defaults come from packet queues, so treat them as a starting point and check them against your own latency target.

## System design backpressure vs load shedding: which one do you need?

Backpressure fits when the source can slow down, and load shedding fits when it can't, so most systems shed at the edge and push back between inner parts.

| Property | Backpressure | Load shedding |
| --- | --- | --- |
| Mechanism | Full queue blocks or signals the producer | Reject excess at admission |
| What is lost | Nothing, 1,000 req/s wait upstream | 1,000 req/s rejected (50%) |
| Latency for admitted work | About 180 ms | About 180 ms |
| Failure mode | Stall spreads up the chain | Wrong traffic shed, clients retry |
| Where it lives | Between inner parts | At the edge |

Take 2,000 req/s reaching a part that answers 1,000 req/s, with the queue capped at 180 requests. Both designs give the same wait for work that gets in.

```text
wait = queue cap / service rate = 180 req / 1,000 req/s = 0.18 s = 180 ms
```

The cap sets the wait, and the designs differ in where the other 1,000 req/s go. Backpressure slows the producer. Load shedding drops the excess to protect the part.

A queue consumer, a stream or a TCP sender can be told to wait, so backpressure holds the 1,000 req/s at the source and loses nothing.

Anonymous public web traffic keeps arriving whether you answer or not. At the edge you reject the 1,000 req/s that exceed capacity (50% in this extreme case), and the admitted 1,000 req/s finish in about 180 ms.

Backpressure applied along a long chain stalls every part behind the slow one, and blocked threads hold memory while they wait.

Shedding fails when it rejects the wrong class of traffic, or when clients retry their rejected requests and add load.

Rate limiting is a different control. It asks whether this caller should be allowed to start this request now, which is a per-client quota.

The same source frames load shedding as deciding which work to reject so the remaining work finishes within its deadline, which depends on the health of the whole system.

**Backpressure is best for:** queue consumers, streams and TCP senders, where the source can wait.

**Load shedding is best for:** anonymous public web traffic that you can't slow.

## What is backpressure, and how does it fail?

[Backpressure](https://cogore.com/learn/backpressure) is a signal that tells a producer to slow down when a consumer cannot keep up. TCP does it with a receive window, HTTP/2 with stream and connection windows, Reactive Streams with request(n) demand, and brokers with limits such as prefetch.

Every TCP connection already uses it.

[RFC 9113](https://www.rfc-editor.org/rfc/rfc9113.html) applies the idea to HTTP/2: "Flow control is used for both individual streams and for the connection as a whole," and the WINDOW_UPDATE frame "is used to implement flow control."

The [Reactive Streams specification](https://github.com/reactive-streams/reactive-streams-jvm/blob/v1.0.4/README.md) (rule 1.1) says a publisher may not signal more onNext calls than the subscriber requested with request(n).

Backpressure fails when the source can't slow. A browser or a webhook sender keeps sending, so the buffer spills or the call blocks a thread.

If one consumer stalls, the stall moves back hop by hop to the source, and each blocked thread on the way stops serving other requests.

The documented way to slow down is pause(). The [KafkaConsumer Javadoc](https://kafka.apache.org/36/javadoc/org/apache/kafka/clients/consumer/KafkaConsumer.html) says future poll calls "will not return any records from these partitions until they have been resumed." The consumer keeps calling poll() and stays in the group while it works through its backlog.

## What should load shedding drop first, and on which signal?

Load shedding should drop requests nobody is waiting for first, then requests that have queued too long, then requests above a concurrency cap, then the lowest-value class. Each signal is cheaper to read than the next, and each breaks in its own way.

1. Deadline already expired. The caller has left, so finishing the request adds zero goodput. Failure: if no deadline travels with the request, there's nothing to check, and clock skew between hosts makes the check wrong near the edge.
2. Queue wait time, the sojourn time CoDel measures. It reflects what clients feel and doesn't require knowing how fast the service is. Failure: you only see it after requests have already waited.
3. In-flight count. By Little's Law, in-flight = arrival rate × latency, so a static cap goes stale when latency moves. A cap set for 20 ms service times admits too much at 200 ms and too little at 5 ms. A [Resilience4j bulkhead](https://resilience4j.readme.io/docs/bulkhead) is a documented in-process cap, but you still tune the number by hand.
4. Priority class. Shed browse before checkout. Failure: tagging the wrong class as low value, or shedding after parsing, auth and database calls have run, when the rejection costs as much as the answer. The cheapest rejection happens before any of that.

[Envoy's adaptive concurrency filter](https://www.envoyproxy.io/docs/envoy/latest/configuration/http/http_filters/adaptive_concurrency_filter) replaces the hand-tuned cap in item 3. Its documentation describes a gradient controller that adjusts the allowed number of concurrent requests from "sampled latencies", so the in-flight limit follows the service as it slows or recovers.

A 503 that clients retry at once turns a shed into a retry storm, so pair rejections with `Retry-After`, jittered backoff and a retry limit. You can test shedding by class in the [rate limiter challenge](https://cogore.com/c/rate-limiter).

The [Hystrix README](https://github.com/Netflix/Hystrix) says the project "is no longer in active development, and is currently in maintenance mode". For bulkheads and circuit breakers, use Resilience4j.

## How should clients react to 429 and 503?

A client should read 429 as "you, specifically, are sending too much" and 503 as "the server can't take this right now", and wait before retrying either one.

[RFC 6585](https://www.rfc-editor.org/rfc/rfc6585) says 429 "indicates that the user has sent too many requests in a given amount of time". [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110) says 503 "indicates that the server is currently unable to handle the request due to a temporary overload or scheduled maintenance".

Immediate retries multiply the load the server is already refusing:

```text
offered load = arrival rate x (1 + retries per request)
             = 2,000 req/s x (1 + 3) = 8,000 req/s (worst case)
```

A server that sheds with 503 while clients retry three times at once can see up to 4x the traffic it was already refusing.

1. Read Retry-After first. RFC 9110 defines it as the header that "indicates how long the user agent ought to wait before making a follow-up request", and its value is either an HTTP-date or delay-seconds. Parse both forms: a client that only parses integers falls back to an immediate retry whenever the server sends a date.
2. Back off exponentially with jitter when there's no header. Double the maximum wait after each failure, then sleep a random time between 0 and that maximum. Without the random part, clients that failed together retry together.
3. Cap attempts. The [AWS Builders' Library article on timeouts, retries, and backoff with jitter](https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/) warns that "when failures are caused by overload, retries that increase load can make matters significantly worse." Stop after 3 attempts and return the error to the caller.
4. Add a retry budget. [Google's SRE guidance on overload](https://sre.google/sre-book/handling-overload/) describes "a per-request retry budget of up to 3 attempts". Add a client-wide limit on retries as a share of recent requests, so a long outage doesn't multiply load. Choose that share from how much extra load the server can absorb.
5. Retry only safe requests. A retried POST can run twice unless it carries an idempotency key. The [notifications challenge](https://cogore.com/c/notifications) is a place to practice pairing retries with duplicate protection.

With these rules in place, offered load during shedding stays near 2,000 req/s plus a small, spread-out trickle, and refused clients return after the delay the server asked for.

## System design backpressure vs load shedding vs more servers: which costs less?

| Criterion | Shed at the edge | Bounded queue | Add servers |
| --- | --- | --- | --- |
| Parts at 1,020 req/s | 1 | 1 | 2 |
| Requests lost at 1,020 req/s | about 2% | about 2% | 0% |
| Peak capacity paid for | never | never | all month |
| Requests lost at 2,000 req/s | about 50% | about 50% | 0% with 2 parts |

The cheapest design is the one that meets p99, the cost cap and the error rate with the fewest parts, and at a mild peak that design sheds. A design that sheds 2% and meets p99 passes. A design that serves 100% at 9 s p99 fails.

Take a peak of 1,020 req/s against a part that answers 1,000 req/s. The excess is 20 req/s, about 2%, and shedding or a bounded queue rejects it while keeping p99 inside the target on 1 part.

Adding a server serves everything but costs 2 parts vs 1, and you pay for the peak all month. A new server also starts after the overload has begun.

At 2,000 req/s against 1,000 req/s, shedding drops 50% and fails most error-rate targets. There you'll need more capacity or a cache.

Cost is parts times price per part, and the USD/mo figures live at cogore.com/numbers. You can watch both designs run on the same case at [no shedding vs load shedding](https://cogore.com/vs/no-shedding-vs-load-shedding).

- Shed at the edge when you can't slow the source and the overload is small and short.
- Use a bounded queue when you can slow the source, or bursts are brief and the wait budget holds.
- Add servers when load stays above one part and the error target is near 0%.

The simulator is deterministic, so a design gets the same result every run. [Try each design against p99, cost and error targets on the level map](https://cogore.com/map).

## Frequently asked questions

### What is the difference between backpressure and load shedding?

Backpressure slows the source, so all work is kept and waits longer. Load shedding rejects some work so admitted requests stay inside the latency target. Most systems need both: backpressure for queue consumers and TCP senders, shedding for public web traffic.

### Does Kafka implement backpressure?

Kafka consumers pull records, so they set their own pace, and [pause() and resume()](https://kafka.apache.org/36/javadoc/org/apache/kafka/clients/consumer/KafkaConsumer.html) stop and restart fetching from chosen partitions. Keep calling poll() while paused.

### Should I return 429 or 503 when shedding?

Return 503 when the server is overloaded and 429 when one client exceeded its own limit. Send a Retry-After header with either one so clients know when to come back.

### Why is an unbounded queue bad?

Wait equals queue depth divided by throughput, so depth is latency. At 1,000 req/s, 5,000 queued requests mean the next arrival waits 5 s, which can pass the client timeout. A bounded queue caps the wait.

## What should you do next?

Apply the system design backpressure vs load shedding choice to your own queues in three passes, then test it on a board.

**Today:** For each queue, write down whether its source can slow. Mark backpressure for yes and shedding for no.

**This week:** Compute max depth = service rate × wait budget for each queue, then set that number as the cap in config.

**Next release:** Ship three changes:

- An expired-deadline check, so workers skip requests whose client has already left.
- A Retry-After header on every 429 and 503.
- Jittered exponential backoff with a retry limit in each client.

Then [play level 1](https://cogore.com/play/signal-01) and fix what breaks, asking the same two questions of the board: can the source slow, and what is the depth cap?

## Sources

[RFC 6585: Additional HTTP Status Codes](https://www.rfc-editor.org/rfc/rfc6585) · [RFC 9110: HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110) · [RFC 8289: Controlled Delay Active Queue Management](https://www.rfc-editor.org/rfc/rfc8289) · [RFC 9113: HTTP/2](https://www.rfc-editor.org/rfc/rfc9113.html) · [Reactive Streams specification](https://github.com/reactive-streams/reactive-streams-jvm/blob/v1.0.4/README.md) · [KafkaConsumer Javadoc](https://kafka.apache.org/36/javadoc/org/apache/kafka/clients/consumer/KafkaConsumer.html) · [Resilience4j Bulkhead](https://resilience4j.readme.io/docs/bulkhead) · [Adaptive Concurrency, Envoy documentation](https://www.envoyproxy.io/docs/envoy/latest/configuration/http/http_filters/adaptive_concurrency_filter). Every other source is linked where the article cites it.

Facts checked on 27 December 2026 against 11 sources.
