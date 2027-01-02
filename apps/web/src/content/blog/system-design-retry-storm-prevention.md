---
description: Need system design retry storm prevention? Retry at one layer, cap retries with a budget, add jitter, and shed load. Compare fixes by cost, cheapest first.
faq:
  - answer: Prevent a retry storm by limiting total retries as well as the spacing between them. Retry at one layer, cap retries with a budget tied to successful calls, add exponential backoff with jitter, and retry only idempotent requests. Let the server shed load by rejecting requests early, so callers stop adding work.
    question: How do I prevent a retry storm?
  - answer: "A count is too high once it pushes offered load past what the failing part can answer. Per-call limits hide this because attempts multiply across layers: when a client and a gateway both retry, each client attempt triggers a full round of gateway attempts. A retry budget tied to successful calls caps the total even when every call fails."
    question: How many retries are too many?
  - answer: Exponential backoff with jitter alone is not enough, because jitter changes when retries arrive and the count stays the same. The same failed calls still come back, just spread out. Pair backoff with a retry budget or a single retrying layer so total load falls under capacity.
    question: Is exponential backoff alone enough?
  - answer: "Retry a POST only when a duplicate won't hurt. Send an idempotency key so the server can recognize a repeat and return the first result instead of creating a second order or charge. Without a key, you can't tell whether a timed-out POST already succeeded."
    question: Should I retry POST requests?
image: /blog/system-design-retry-storm-prevention/featured-d7eecc4a717b.webp
image_alt: "Illustration for System design retry storm prevention: 5 fixes"
publishDate: "2026-11-01"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/system-design-retry-storm-prevention#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1121708\",\"@type\":\"Thing\",\"description\":\"state or event of not meeting a desired or intended objective\",\"name\":\"Failure\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Failure\",\"https://www.wikidata.org/wiki/Q1121708\",\"https://www.google.com/search?kgmid=/g/11gf96pcdj\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1417920\",\"@type\":\"Thing\",\"description\":\"rate-seeking algorithm\",\"name\":\"Exponential backoff\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Exponential_backoff\",\"https://www.wikidata.org/wiki/Q1417920\"]}],\"dateModified\":\"2027-01-02\",\"datePublished\":\"2026-11-01\",\"description\":\"Need system design retry storm prevention? Retry at one layer, cap retries with a budget, add jitter, and shed load. Compare fixes by cost, cheapest first.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Limit the total number of retries, as well as the spacing between them. Let one layer own retries, cap them with a budget tied to successful calls, space them with exponential backoff and jitter, and retry only idempotent requests. On the server, shed load by rejecting requests early, so callers stop adding work.\"},\"name\":\"How do I prevent a retry storm?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A count is too high once it pushes offered load past what the failing part can answer. Per-call limits hide this because attempts multiply across layers: when a client and a gateway both retry, each client attempt triggers a full round of gateway attempts. A retry budget tied to successful calls caps the total, so the limit holds even when every call fails.\"},\"name\":\"How many retries are too many?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"No. Backoff and jitter change when retries arrive, and the count stays the same, so the same failed calls still come back, just spread out. Pair backoff with a retry budget or a single retrying layer so total load falls under capacity.\"},\"name\":\"Is exponential backoff alone enough?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Retry a POST only when a duplicate won't hurt. Send an idempotency key so the server can recognize a repeat and return the first result instead of creating a second order or charge. Without a key, you can't tell whether a timed-out POST already succeeded.\"},\"name\":\"Should I retry POST requests?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1052698\",\"@type\":\"Thing\",\"description\":\"clock deviation from perfect periodicity\",\"name\":\"Jitter\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Jitter\",\"https://www.wikidata.org/wiki/Q1052698\",\"https://www.google.com/search?kgmid=/m/0bb8g\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q88265704\",\"@type\":\"Thing\",\"description\":\"infrastructure layer for facilitating service-to-service communication\",\"name\":\"Service mesh\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Service_mesh\",\"https://www.wikidata.org/wiki/Q88265704\",\"https://www.google.com/search?kgmid=/g/11fn1gn3sc\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q780442\",\"@type\":\"Organization\",\"description\":\"peer-to-peer ridesharing, food delivery, and transportation network company headquartered in San Francisco, California\",\"name\":\"Uber\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Uber\",\"https://www.wikidata.org/wiki/Q780442\",\"https://www.google.com/search?kgmid=/g/11bymsn075\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\",\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q368988\",\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q456157\",\"@type\":\"Organization\",\"description\":\"subsidiary of Amazon that provides on-demand cloud computing platforms on a metered pay-as-you-go basis\",\"name\":\"Amazon Web Services\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_Web_Services\",\"https://www.wikidata.org/wiki/Q456157\",\"https://www.google.com/search?kgmid=/m/05nrgx\"]}],\"name\":\"System design retry storm prevention: 5 fixes\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/bqd2iJ8ynTdrHDPMMRqjE0go5krk-bi5.webp\"},\"url\":\"https://cogore.com/blog/system-design-retry-storm-prevention\"},{\"@id\":\"https://cogore.com/blog/system-design-retry-storm-prevention#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1121708\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1417920\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Metastable Failures in Distributed Systems (HotOS paper)\",\"url\":\"https://sigops.org/s/conferences/hotos/2021/papers/hotos21-s11-bronson.pdf\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9110: HTTP Semantics\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9110.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Exponential Backoff And Jitter | AWS Architecture Blog\",\"url\":\"https://aws.amazon.com/blogs/architecture/exponential-backoff-and-jitter/\"},{\"@type\":\"CreativeWork\",\"name\":\"Retry | gRPC\",\"url\":\"https://grpc.io/docs/guides/retry/\"},{\"@type\":\"CreativeWork\",\"name\":\"Circuit breakers (proto) | Envoy documentation\",\"url\":\"https://www.envoyproxy.io/docs/envoy/latest/api-v3/config/cluster/v3/circuit_breaker.proto\"},{\"@type\":\"CreativeWork\",\"name\":\"About Cogore\",\"url\":\"https://cogore.com/about\"}],\"dateModified\":\"2027-01-02\",\"datePublished\":\"2026-11-01\",\"description\":\"Need system design retry storm prevention? Retry at one layer, cap retries with a budget, add jitter, and shed load. Compare fixes by cost, cheapest first.\",\"headline\":\"System design retry storm prevention: 5 fixes\",\"image\":\"https://api.birchseek.com/m/bqd2iJ8ynTdrHDPMMRqjE0go5krk-bi5.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/system-design-retry-storm-prevention#webpage\"},\"keywords\":[\"system design retry storm prevention\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/system-design-retry-storm-prevention#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1052698\"},{\"@id\":\"https://www.wikidata.org/wiki/Q88265704\"},{\"@id\":\"https://www.wikidata.org/wiki/Q780442\"},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\"},{\"@id\":\"https://www.wikidata.org/wiki/Q368988\"},{\"@id\":\"https://www.wikidata.org/wiki/Q456157\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2943},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - retry storm
  - system design
  - retry budget
  - exponential backoff
  - load shedding
  - idempotency
title: "System design retry storm prevention: 5 fixes"
updatedDate: "2027-01-02"
---

**System design retry storm prevention starts with a cap on total retries. Retry at one layer only, tie a retry budget to successful calls, add exponential backoff with jitter, retry only idempotent requests, and let the server shed load and signal overload. The cheapest fix that returns offered load below the failing part's capacity wins.**

System design retry storm prevention matters to engineers and students who design services that call other services. A dependency blips for a few seconds, and the pager keeps ringing for an hour because each failed call returns as more calls to a service that is already struggling.

By the end, you'll be able to compute the load retries create, compare it with capacity, and order the fixes by cost, using one dependency that answers a fixed 1,000 req/s.

> **Key Takeaways**
> - Worst-case load grows as K^N: 3 attempts across 3 layers is up to 27 attempts at the bottom part per user call.
> - Jitter changes when retries arrive, not how many. Only a retry budget or one retrying layer cuts the total.
> - Never resend a 4xx unchanged, and never retry a POST that lacks an idempotency key.
> - Load shedding protects a dependency even when callers misbehave. A circuit breaker only helps callers that have one.

## What is a retry storm, and why does it outlast the outage?

A retry storm is a surge of repeated requests that clients send after failures, adding load to a dependency that is already struggling. If the extra load keeps the dependency above capacity, the failure sustains itself and can last long after the original trigger is gone.

![Illustration for What is a retry storm, and why does it outlast the outage?](/blog/system-design-retry-storm-prevention/image-1-473d10748f32.webp)

The name for this is a metastable failure. The HotOS paper "[Metastable Failures in Distributed Systems](https://sigops.org/s/conferences/hotos/2021/papers/hotos21-s11-bronson.pdf)" describes failures that persist after their trigger is removed, and it names retries as one mechanism that sustains them.

Assume a dependency answers 1,000 req/s and normal load is 800 req/s. For 10 s it answers almost nothing, and every client makes 3 attempts per call.

```text
Offered load after the blip = 800 req/s x 3 attempts = 2,400 req/s
Capacity                    = 1,000 req/s
Excess                      = 1,400 req/s, so the queue never drains
```

At 02:47 errors are at 100%. The blip ended 10 s ago and the trigger is gone, yet the pager is still loud.

The dependency can answer 1,000 req/s, but it receives 2,400 req/s. Most calls still time out and return as more retries.

Nested layers make it worse, because every layer that retries multiplies the attempts that reach the layer below.

## How do retries multiply load across layers?

A retry layer turns one failed call into up to K attempts, and the layer below counts every attempt as a new call, so the factors multiply down the stack.

Assume user calls arrive at 800 req/s. Each layer makes K = 3 attempts (1 original and 2 retries), and N = 3 layers retry.

The database at the bottom can answer 1,000 req/s. In the worst case, every attempt fails.

```text
user calls into layer 1:        800 req/s
layer 1 -> layer 2:   800 x 3 =   2,400 req/s
layer 2 -> layer 3: 2,400 x 3 =   7,200 req/s
layer 3 -> database: 7,200 x 3 = 21,600 req/s

formula: 800 x 3^3 = 21,600 req/s
database capacity:               1,000 req/s
offered load / capacity = 21.6
```

Each user call can become 27 attempts at the database. The database is offered 21,600 req/s and answers 1,000 req/s, so it saturates first.

Its queue grows, and latency passes every timeout. The timeouts trigger more retries.

The upper layers stay healthy. Layer 1 handles 800 req/s of fresh work, and each layer only waits for an answer and resends. Their dashboards look calm while the bottom part drowns.

Healthy traffic leaves only 200 req/s of headroom (1,000 minus 800). One retrying layer in the worst case already offers 2,400 req/s, which is over capacity by itself.

The extra factors of K are often invisible in your own code. Three places often hide them:

- A shared client library that retries without telling the caller.
- A proxy or service mesh that retries on top of the client.
- A user who presses refresh during the outage.

Count each of them as a layer when you count N.

## Which requests are safe to retry?

A request is safe to retry when sending it twice has the same effect as sending it once and the error says the fault is temporary.

[RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) calls a method idempotent "if the intended effect on the server of multiple identical requests with that method is the same as the effect for a single such request." It adds that "PUT, DELETE, and safe request methods are idempotent." POST is not on that list.

1. Retry GET, HEAD, PUT and DELETE after a timeout or reset. A repeat leaves the server in the same state.
2. Retry POST only with an [idempotency key](https://cogore.com/learn/idempotency). The server remembers the key and returns the first result, so a retried card charge does not bill twice.
3. Wait out a 503. RFC 9110 says it means the server is unable to handle the request "due to a temporary overload or scheduled maintenance." It may send Retry-After with a wait time. A client that retries sooner keeps the overload going.
4. Don't resend a 4xx unchanged. RFC 9110 says the 4xx class "indicates that the client seems to have erred," so the same request fails the same way.
5. Stop when the retry budget is empty or the circuit breaker is open, because extra attempts land on a part that is already over capacity.
6. Stop when a layer above owns the retry, so inner layers don't multiply attempts.

| Call type | Safe to retry | Condition |
|---|---|---|
| GET, PUT, DELETE | Yes | Timeout or reset, with backoff and jitter |
| POST with idempotency key | Yes | Same key on every attempt |
| POST without a key | No | The first attempt may have succeeded |
| Any call that got a 4xx | No | Change the request first |
| Any call that got a 503 | Later | After Retry-After, inside the budget |

## How do backoff, jitter and retry budgets help system design retry storm prevention?

Backoff with jitter spreads retries across time, and a [token-bucket retry budget](https://cogore.com/learn/token-bucket) caps how many retries happen at all. Apply them in that order.

Exponential backoff makes each client wait longer after each failure. Without jitter, clients that failed together retry together.

If 1,000 clients fail at t = 0 and all retry after exactly 100 ms, 1,000 requests land in the same millisecond. With full jitter, each client waits a random time between 0 and 100 ms, and the same 1,000 retries arrive at about 10 per ms.

It's still 1,000 retries in total. Only the peak drops.

The [AWS Architecture Blog post](https://aws.amazon.com/blogs/architecture/exponential-backoff-and-jitter/) on exponential backoff and jitter recommends adding jitter to backoff and names three variants: Full Jitter, Equal Jitter and Decorrelated Jitter.

Jitter doesn't cure a storm. If the dependency is down for 10 seconds, every client still retries, and the load is still K times higher.

A retry budget caps the total by limiting retries to a ratio of successful calls. Each success adds a fraction of a token to the bucket, and each retry spends a whole token. When the bucket is empty, the client fails fast.

Say a dependency can answer 1,000 req/s and gets 800 req/s of successful calls. A budget of 10% retries per successful call adds at most 80 req/s, so offered load is 880 req/s, under capacity. With 3 attempts per call, the same traffic offers up to 2,400 req/s.

Size the budget on purpose. Don't guess. A budget that is too small gives up on real transient errors, and users see failures that one retry would have fixed.

A budget that is too large lets retries push offered load above capacity again. At 800 req/s, a 40% budget allows 320 retries/s and offers 1,120 req/s against 1,000 req/s of capacity.

A budget tied to successful calls also shrinks by itself. When the dependency is down, successes fall toward 0, so the allowed retries fall with them.

Use the settings your stack already has. The [gRPC retry documentation](https://grpc.io/docs/guides/retry/) shows a retry policy and a `retryThrottling` block with `maxTokens` and `tokenRatio`, which is an official example of a retry budget.

[Envoy's cluster circuit breaker settings](https://www.envoyproxy.io/docs/envoy/latest/api-v3/config/cluster/v3/circuit_breaker.proto) include a `retry_budget`, described as a limit on concurrent retries in relation to the number of active requests, with a `budget_percent` field. Envoy bounds retries by concurrency, not by a rate per successful call, so check which one you are configuring.

If you set `maxTokens` to 10 and `tokenRatio` to 0.1 in a gRPC service config, the bucket holds at most 10 tokens, and each success refills 0.1 of one. That is one retry earned per 10 successes, a 10% ratio.

During a burst of failures the bucket drains and retries stop. During normal traffic it refills, and isolated errors still get their retry. Tune both values against your own error rate and the dependency's capacity in req/s.

## Why should only one layer retry?

A single layer should own retries because every extra retrying layer multiplies the attempts below it, and one owner turns K^N back into K. The other layers make one attempt each. When that attempt fails, they pass the error up.

Uber Engineering describes the same idea. The company says its engineers "built error ownership to pinpoint where a failure starts and stop unnecessary retries from spreading across our service mesh."

One place owns the decision to retry, and the failure travels up to it.

Keep the earlier 800 req/s of user calls. Assume the edge owns retries at K = 3, and the API layer and the service layer each try once and return the error upward. The bottom part then sees at most 800 x 3 = 2,400 req/s, not 800 x 27 = 21,600.

```text
before: 800 req/s x 3 x 3 x 3 = 21,600 req/s worst case
after:  800 req/s x 3         =  2,400 req/s worst case
capacity of the bottom part   =  1,000 req/s
```

2,400 req/s is still above 1,000 req/s. One-layer retries cut the load by a factor of 9 and leave the bottom part saturated, so the retry budget and server-side shedding still have work to do.

The design has a failure mode, and it's easy to miss. If the owning layer crashes or is configured wrong, nobody retries, and transient errors that a second attempt would have cleared reach users.

Choose the owner with that risk in mind. The best owner is the layer closest to the user that can judge whether the call is still worth making: it knows how much of the deadline is left and whether the user is still waiting.

## Load shedding, circuit breaker or backpressure: which stops a retry storm?

Load shedding stops a retry storm at the dependency, a [circuit breaker](https://cogore.com/blog/system-design-circuit-breaker-pattern) stops it at the caller, and backpressure slows it at the producer.

| Defense | What it does | Cost | Failure mode |
| --- | --- | --- | --- |
| [Load shedding](https://cogore.com/learn/load-shedding) | Server rejects excess work to stay at capacity | Some users get errors on purpose | Sheds the wrong requests, or clients retry the rejections |
| [Circuit breaker](https://cogore.com/learn/circuit-breaker) | Caller stops calling a failing dependency | Also blocks calls that would have worked | Flaps open and closed, or a half-open probe floods |
| [Backpressure](https://cogore.com/learn/backpressure) | A signal tells the producer to slow down | Producers must honor it | Signal ignored, or it arrives too late |

Take a dependency that answers 1,000 req/s while retries push 2,400 req/s at it. With shedding, the server admits 1,000 req/s and rejects the other 1,400 req/s at once.

A rejection is cheap, so the part keeps answering at capacity. Without shedding, it slides below 1,000 req/s while it grinds through requests that have already timed out.

A rejection needs a clear label: a 503 with a Retry-After header. Clients that honor it back off. Clients that ignore it retry the rejections, which is the main way shedding fails.

Budgets and jitter need every client to behave. [Shedding and backpressure protect the dependency](https://cogore.com/blog/backpressure-vs-load-shedding) even when clients don't.

A circuit breaker runs inside each caller, so it only helps for callers that have one. It also stops good calls while it's open.

The three differ in cost. A breaker is a setting per caller. Shedding needs a rule for which requests to drop. Backpressure needs changes at both ends of a connection.

- Load shedding fits when you own the dependency and can't control the callers.
- A circuit breaker fits when you own the caller and the failing dependency belongs to someone else.
- Backpressure fits when you own both the producer and the consumer, as with a queue or a stream.

## System design retry storm prevention: which fix comes first?

Apply the cheapest fix first: one retrying layer, then a 10% retry budget, then jitter and load shedding, and buy capacity only when steady load sits near 1,000 req/s.

Assume 800 user calls/s, 3 attempts per call (K = 3), 3 layers deep (N = 3), and a bottom part that answers 1,000 req/s. During a blip every call fails, which is the worst case. They're arithmetic, not measurements.

| Step | Offered load at the bottom part | Against 1,000 req/s |
| --- | --- | --- |
| No controls: 800 × 3^3 | 21,600 req/s | 21.6 times over |
| One retrying layer: 800 × 3 | 2,400 req/s | 2.4 times over |
| Plus 10% budget: 800 + 80 | 880 req/s | Under |
| Plus jitter | 880 req/s, flatter peak | Under |
| Plus load shedding | 1,000 req/s at most, even in a spike | At the limit |

1. Cut retries to one layer. Set the inner layers to a single attempt and pass errors up. Expect 2,400 req/s. A shared client library with a default retry is the usual leak.
2. Add a 10% retry budget. Allow 1 retry per 10 successful calls: 80 extra req/s, so 880 req/s total. A budget that is too small gives up on short blips that one retry would have cleared.
3. Add jitter. The total stays at 880 req/s. Retries spread across the backoff window instead of landing together, so the peak is lower.
4. Add load shedding at the part. It rejects the excess, so a spike beyond the budget still leaves 1,000 req/s offered. The cost is deliberate errors for some users.
5. Add capacity last. Steps 1 and 2 are config changes, while more servers mean new infrastructure and new cost. Capacity becomes the right fix when steady load is already near 1,000 req/s, because then even 880 req/s of retried traffic leaves no headroom.

To try a design yourself, build the dependency and its callers in the [Cogore sandbox](https://cogore.com/sandbox) and run it twice. [Cogore's About page](https://cogore.com/about) says "The same design always gets the same result," so both runs should match.

Then open the [level map](https://cogore.com/map) and pick a level. A cheaper design that meets the targets earns more stars.

## Frequently asked questions

### How do I prevent a retry storm?

Limit the total number of retries, as well as the spacing between them. Let one layer own retries, cap them with a budget tied to successful calls, space them with exponential backoff and jitter, and retry only idempotent requests. On the server, shed load by rejecting requests early, so callers stop adding work.

### How many retries are too many?

A count is too high once it pushes offered load past what the failing part can answer. Per-call limits hide this because attempts multiply across layers: when a client and a gateway both retry, each client attempt triggers a full round of gateway attempts. A retry budget tied to successful calls caps the total, so the limit holds even when every call fails.

### Is exponential backoff alone enough?

No. Backoff and jitter change when retries arrive, and the count stays the same, so the same failed calls still come back, just spread out. Pair backoff with a retry budget or a single retrying layer so total load falls under capacity.

### Should I retry POST requests?

Retry a POST only when a duplicate won't hurt. Send an idempotency key so the server can recognize a repeat and return the first result instead of creating a second order or charge. Without a key, you can't tell whether a timed-out POST already succeeded.

## What to do next

System design retry storm prevention comes down to three steps, ordered by effort.

- Today, list every layer that retries: the client library, the proxy, the service and the user. Write down K, the attempts per call, for each layer.
- This week, pick one owning layer. Add a retry budget and jitter there, and make servers return 503 with a Retry-After header under overload.
- After that, build the design on a board and compare what each change costs.

Start the board work with [level 1 on Cogore](https://cogore.com/play/signal-01). You watch a part saturate when offered load passes what it can answer, then fix it and run the same test again.

## Sources

[Metastable Failures in Distributed Systems (HotOS paper)](https://sigops.org/s/conferences/hotos/2021/papers/hotos21-s11-bronson.pdf) · [RFC 9110: HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110.html) · [Exponential Backoff And Jitter | AWS Architecture Blog](https://aws.amazon.com/blogs/architecture/exponential-backoff-and-jitter/) · [Retry | gRPC](https://grpc.io/docs/guides/retry/) · [Circuit breakers (proto) | Envoy documentation](https://www.envoyproxy.io/docs/envoy/latest/api-v3/config/cluster/v3/circuit_breaker.proto) · [About Cogore](https://cogore.com/about)

Facts checked on 30 October 2026 against 6 sources.
