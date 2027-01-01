---
description: Which system design rate limiting algorithm fits? Use token bucket for bursts, leaky bucket for steady load, window counters for quotas. Compare all five.
faq:
  - answer: Pick the algorithm by traffic shape. Use a token bucket for bursty clients when the backend can absorb a burst of bucket size, a leaky bucket for a steady backend that tolerates queue wait, and a fixed or sliding window counter for a strict quota per period.
    question: Which rate limiting algorithm should I use?
  - answer: A token bucket lets a burst through, while a leaky bucket queues requests and drains them at a fixed rate. The token bucket spends saved tokens, so a burst up to the bucket size passes with no added wait. The leaky bucket smooths load and adds queue wait to p99.
    question: What separates token bucket from leaky bucket?
  - answer: A fixed window can pass twice the limit because the counter resets at each boundary, so a client can spend a full quota just before it and another just after. With a limit of 100 req/s, 100 requests at 0.9 s and 100 at 1.1 s all pass.
    question: Why does a fixed window allow twice the limit?
  - answer: A rate limiter should fail open if the backend can take unchecked load for the length of an outage, and fail closed if that load would saturate it. Failing closed rejects every client. The right choice depends on what the backend can survive.
    question: Should a rate limiter fail open or fail closed?
  - answer: Any shared store that updates a counter atomically works for rate limiting across servers, so Redis is not required. Every server must read and write one count per client, and Redis is one such store. The cost is a network hop on every request.
    question: Do I need Redis to rate limit across servers?
image: /blog/system-design-rate-limiting-algorithm/featured-0ce23157cc96.webp
image_alt: "Illustration for System design rate limiting algorithm: How to pick"
publishDate: "2026-11-07"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/system-design-rate-limiting-algorithm#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q121366924\",\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q386456\",\"@type\":\"Thing\",\"description\":\"scheduling algorithm for network transmissions\",\"name\":\"Token bucket\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Token_bucket\",\"https://www.wikidata.org/wiki/Q386456\",\"https://www.google.com/search?kgmid=/m/046lg1\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\",\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]}],\"dateModified\":\"2027-01-01\",\"datePublished\":\"2026-11-07\",\"description\":\"Which system design rate limiting algorithm fits? Use token bucket for bursts, leaky bucket for steady load, window counters for quotas. Compare all five.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Pick the algorithm by traffic shape. Use a token bucket for bursty clients when the backend can absorb a burst of bucket size, a leaky bucket for a steady backend that tolerates queue wait, and a fixed or sliding window counter for a strict quota per period.\"},\"name\":\"Which rate limiting algorithm should I use?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A token bucket lets a burst through, while a leaky bucket queues requests and drains them at a fixed rate. The token bucket spends saved tokens, so a burst up to the bucket size passes with no added wait. The leaky bucket smooths load and adds queue wait to p99.\"},\"name\":\"What separates token bucket from leaky bucket?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A fixed window can pass twice the limit because the counter resets at each boundary, so a client can spend a full quota just before it and another just after. With a limit of 100 req/s, 100 requests at 0.9 s and 100 at 1.1 s all pass.\"},\"name\":\"Why does a fixed window allow twice the limit?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A rate limiter should fail open if the backend can take unchecked load for the length of an outage, and fail closed if that load would saturate it. Failing closed rejects every client. The right choice depends on what the backend can survive.\"},\"name\":\"Should a rate limiter fail open or fail closed?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Any shared store that updates a counter atomically works for rate limiting across servers, so Redis is not required. Every server must read and write one count per client, and Redis is one such store. The cost is a network hop on every request.\"},\"name\":\"Do I need Redis to rate limit across servers?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q592860\",\"@type\":\"Thing\",\"description\":\"type of error-detection protocol at the data link layer, and transport layer for TCP\",\"name\":\"Sliding window protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Sliding_window_protocol\",\"https://www.wikidata.org/wiki/Q592860\",\"https://www.google.com/search?kgmid=/m/02x6h0s\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\",\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q207316\",\"@type\":\"Thing\",\"description\":\"lightweight programming language\",\"name\":\"Lua\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Lua\",\"https://www.wikidata.org/wiki/Q207316\",\"https://www.google.com/search?kgmid=/m/0chpd\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q11135\",\"@type\":\"Thing\",\"description\":\"label used to identify a network interface of a computer or other network node\",\"name\":\"IP address\",\"sameAs\":[\"https://en.wikipedia.org/wiki/IP_address\",\"https://www.wikidata.org/wiki/Q11135\",\"https://www.google.com/search?kgmid=/m/03vms\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q97446087\",\"@type\":\"Thing\",\"description\":\"HTTP response status code\",\"name\":\"HTTP 429\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP_429\",\"https://www.wikidata.org/wiki/Q97446087\"]}],\"name\":\"System design rate limiting algorithm: How to pick\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/uYd6SQvh5MBBP24PgSwUytq2yaGnAtaS.webp\"},\"url\":\"https://cogore.com/blog/system-design-rate-limiting-algorithm\"},{\"@id\":\"https://cogore.com/blog/system-design-rate-limiting-algorithm#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q121366924\"},{\"@id\":\"https://www.wikidata.org/wiki/Q386456\"},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Designing Scalable Rate Limiting Systems: Algorithms, Architecture, and Distributed Solutions\",\"url\":\"https://arxiv.org/html/2602.11741\"},{\"@type\":\"CreativeWork\",\"name\":\"Scaling your API with rate limiters\",\"url\":\"https://stripe.com/blog/rate-limiters\"},{\"@type\":\"CreativeWork\",\"name\":\"Module ngx_http_limit_req_module\",\"url\":\"https://nginx.org/en/docs/http/ngx_http_limit_req_module.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Throttle requests to your REST APIs for better throughput in API Gateway\",\"url\":\"https://docs.aws.amazon.com/apigateway/latest/developerguide/api-gateway-request-throttling.html\"},{\"@type\":\"CreativeWork\",\"name\":\"INCR | Docs (Redis)\",\"url\":\"https://redis.io/docs/latest/commands/incr/\"},{\"@type\":\"CreativeWork\",\"name\":\"Scripting with Lua | Docs (Redis)\",\"url\":\"https://redis.io/docs/latest/develop/programmability/eval-intro/\"},{\"@type\":\"CreativeWork\",\"name\":\"Redis programmability | Docs (Redis)\",\"url\":\"https://redis.io/docs/latest/develop/programmability/\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 6585: Additional HTTP Status Codes\",\"url\":\"https://www.rfc-editor.org/rfc/rfc6585\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9110: HTTP Semantics\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9110\"},{\"@type\":\"CreativeWork\",\"name\":\"RateLimit header fields for HTTP\",\"url\":\"https://datatracker.ietf.org/doc/draft-ietf-httpapi-ratelimit-headers/\"}],\"dateModified\":\"2027-01-01\",\"datePublished\":\"2026-11-07\",\"description\":\"Which system design rate limiting algorithm fits? Use token bucket for bursts, leaky bucket for steady load, window counters for quotas. Compare all five.\",\"headline\":\"System design rate limiting algorithm: How to pick\",\"image\":\"https://api.birchseek.com/m/uYd6SQvh5MBBP24PgSwUytq2yaGnAtaS.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/system-design-rate-limiting-algorithm#webpage\"},\"keywords\":[\"system design rate limiting algorithm\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/system-design-rate-limiting-algorithm#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q592860\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"},{\"@id\":\"https://www.wikidata.org/wiki/Q207316\"},{\"@id\":\"https://www.wikidata.org/wiki/Q11135\"},{\"@id\":\"https://www.wikidata.org/wiki/Q97446087\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2956},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"email\":\"contact@cogore.com\",\"image\":{\"@id\":\"https://cogore.com/#logo\"},\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]}],\"legalName\":\"Internet Technology Services LLC\",\"logo\":{\"@id\":\"https://cogore.com/#logo\",\"@type\":\"ImageObject\",\"contentUrl\":\"https://cogore.com/icons/chip-512.png\",\"url\":\"https://cogore.com/icons/chip-512.png\"},\"name\":\"Cogore\",\"sameAs\":[\"https://github.com/zhom/cogore\"],\"url\":\"https://cogore.com/\"}]}"
tags:
  - rate limiting
  - system design
  - token bucket
  - leaky bucket
  - redis
  - load shedding
title: "System design rate limiting algorithm: How to pick"
updatedDate: "2027-01-01"
---

**A system design rate limiting algorithm admits at most N req/s so that a part answering M req/s survives, with N set at or below M. Pick token bucket for bursty clients and a backend that can absorb a burst, leaky bucket for a steady backend, and window counters for strict quotas.**

The problem usually shows up as one saturated part: 2,000 req/s reach a database that answers 1,000 req/s, and p99 climbs. The same numbers sit behind an interview prompt asking for a system design rate limiting algorithm, and both start at the part that saturates first.

After reading, you can size a limit against that backend, pick one of five algorithms, enforce it across servers, and plan for limiter failure and client retries.

> **Key Takeaways**
> - A fixed window limit of 100 req/s can pass 200 req/s at a window boundary.
> - A leaky bucket adds queue wait to p99, while a token bucket adds none but can pass a burst equal to bucket size.
> - Per-server counters multiply the limit: 4 servers at 100 req/s admit 400. A shared atomic counter fixes that at one network hop.
> - A per-client limit doesn't bound total backend load. That needs load shedding and capacity.

## What does a rate limiting algorithm protect in system design?

A rate limiting algorithm decides which requests a service admits and which it rejects or delays, so the load reaching a part stays below what that part can answer. The limit is a number set against the capacity of the part that saturates first, such as a database that answers 1,000 req/s.

![Illustration for What does a rate limiting algorithm protect in system design?](/blog/system-design-rate-limiting-algorithm/image-1-22a7ab829c6d.webp)

Capacity is the most work a part can do each second. Above it, requests wait in a queue, and the wait shows up as latency.

```text
Illustrative figures, not measurements.
Offered load:      2,000 req/s
Database capacity: 1,000 req/s

No limiter:   2,000 - 1,000 = 1,000 req/s join the queue, every second.
              After 10 s, 10,000 requests are waiting. p99 climbs.
With limiter: admit 1,000 req/s, reject 2,000 - 1,000 = 1,000 req/s at the edge.
              Database load = 1,000 req/s. The queue stays flat.
```

On a board, the limiter sits on the trace between the clients and the busy part. It protects three targets: p99 latency, error rate and cost.

Rejected requests count as errors, but they fail fast, while an unlimited queue makes every request slow. You also avoid buying database capacity to carry load it would never sustain.

The limit can't sit above the capacity of the part that saturates first. Set it at 1,500 req/s in front of the same database and 1,500 - 1,000 = 500 req/s still pile up each second.

The simulator's throughput and latency figures are published at cogore.com/numbers.

## How does each system design rate limiting algorithm compare?

Each system design rate limiting algorithm differs in how much state it keeps per client and how large a burst it passes to a backend that answers 1,000 req/s.

| Algorithm | Memory per key | Accuracy | Burst behavior |
| --- | --- | --- | --- |
| Fixed window | One counter | Exact per window, wrong across a boundary | Up to 2x the limit at a boundary |
| Sliding window log | One timestamp per admitted request | Exact | None above the limit |
| Sliding window counter | Two counters | Approximate | Small, depends on traffic shape |
| Token bucket | Two values (tokens, last refill time) | Exact on average rate | Up to bucket size, then the refill rate |
| Leaky bucket | A bounded queue | Exact output rate | None, excess waits or is rejected |

A fixed window resets its counter at each boundary, so two full quotas can land 200 ms apart:

```text
Limit: 1,000 requests per 1 s window. Backend: 1,000 req/s.
Window 1, last 100 ms:  1,000 requests admitted
Window 2, first 100 ms: 1,000 requests admitted
Total: 2,000 requests in 200 ms = 10,000 req/s
Backend answers in 200 ms: 1,000 req/s x 0.2 s = 200
Backlog: 2,000 - 200 = 1,800 requests, about 1.8 s to drain
```

The sliding window log closes that gap. It stores one entry per admitted request, so a 1,000 req/s limit holds up to 1,000 timestamps for each key, and memory grows with the limit.

The sliding window counter keeps two counters and weights the previous one. At 300 ms into a window, with 800 requests in the previous window and 500 in this one, the estimate is 800 x 0.7 + 500 = 1,060, so it rejects.

That estimate assumes the previous window's requests were spread evenly. It drifts when traffic arrives in clumps.

A [token bucket](https://cogore.com/learn/token-bucket) that refills 1,000 tokens/s with a capacity of 200 lets an idle client send 200 requests at once. In the first second it admits up to 200 + 1,000 = 1,200, so the backend sees 200 extra requests that drain in 0.2 s. No request waits in the limiter.

A leaky bucket drains at 1,000 req/s into the backend and queues the rest. With a queue of 200, the last request waits 200 / 1,000 = 0.2 s, which adds 200 ms to p99. Anything past 200 queued is rejected.

The [arXiv paper on rate limiter design](https://arxiv.org/html/2602.11741) opens with the trade-offs between algorithmic precision, availability, consistency, and partition tolerance. On a single key, the same tension shows up as exactness against memory.

Each algorithm has a case where it fits best:

- Fixed window: coarse quotas (per day or per hour) where a boundary burst is harmless.
- Sliding window log: low limits that must be exact, where one timestamp per request is affordable.
- Sliding window counter: high limits on many keys, where a small error is acceptable.
- Token bucket: clients that sit idle and then burst.
- Leaky bucket: a backend that needs a smooth input, with traffic that can tolerate queue wait.

## Token bucket or leaky bucket: which rate limiting algorithm fits your traffic?

A token bucket fits bursty clients in front of a backend that can absorb a burst, and a leaky bucket fits a backend that needs flat load and can tolerate added wait. Pick the token bucket when the latency target leaves no room for queue wait.

Assume a backend that answers 1,000 req/s, a token bucket that refills 800 req/s with a bucket size of 200, and a leaky bucket that drains 1,000 req/s into a queue of 200.

| Criterion | Token bucket | Leaky bucket |
| --- | --- | --- |
| Peak load on backend | 1,000 req/s (800 + 200) | 1,000 req/s drain |
| Added queue wait | 0 ms | Up to 200 ms |
| Excess request | Rejected at once | Queued, rejected when full |
| Load shape at backend | Burst up to bucket size | Flat |

```text
Token bucket: refill 800 req/s, bucket size 200
First second: 800 refilled + 200 stored = 1,000 req/s
Bucket size 500: 800 + 500 = 1,300 req/s, 300 over capacity
Queue wait added: 0 ms
```

The backend sees refill rate plus bucket size in the first second, so bucket size must stay within what it can absorb.

```text
Leaky bucket: drain 1,000 req/s, queue 200
Worst-case wait: 200 / 1,000 = 0.2 s = 200 ms on p99
Backend load: 1,000 req/s, flat
```

[AWS's API Gateway documentation](https://docs.aws.amazon.com/apigateway/latest/developerguide/api-gateway-request-throttling.html) says API Gateway throttles requests "using the token bucket algorithm" and that "the burst is the maximum bucket size." [Stripe's engineering blog](https://stripe.com/blog/rate-limiters) says it uses a token bucket that drips tokens back in and rejects requests when the bucket is empty.

[NGINX's limit_req](https://nginx.org/en/docs/http/ngx_http_limit_req_module.html) names the leaky bucket. Its syntax is `limit_req zone=name [burst=number] [nodelay | delay=number];`.

Without nodelay, excess requests wait until their number passes the burst size, then fail with an error.

A strict quota per period calls for a window counter instead. You can build the [token bucket and leaky bucket](https://cogore.com/blog/token-bucket-vs-leaky-bucket) designs on an empty board in the [Cogore sandbox](https://cogore.com/sandbox) and compare p99 and errors.

## How do you enforce a rate limit across many servers?

To enforce a rate limit across many servers, keep each client's count in one shared store that every server updates atomically, because per-server counters multiply the limit by the number of servers.

```text
limit kept per server:   100 req/s
servers:                 10
one client, spread evenly by the load balancer:
10 x 100 = 1,000 req/s admitted
```

Dividing the limit (100 / 10 = 10 req/s per server) works only if the load balancer spreads each client evenly, and it usually doesn't. A client pinned to one server by a reused connection is cut off at 10 req/s while the global limit allows 100.

First, keep one counter per client in a shared store. The [Redis documentation for INCR](https://redis.io/docs/latest/commands/incr/) includes a "Pattern: Rate limiter" section and describes it as "a special counter that is used to limit the rate at which an operation can be performed."

Each request runs INCR on the client's key, and the first request in a window also sets EXPIRE. If INCR and EXPIRE go out as separate commands and the client dies between them, the docs warn that "the key will be leaked until we see the same IP address again."

A counter with no expiry won't reset, so that client stays blocked after reaching 100.

Second, make the increment and the expiry one atomic step. The [Redis scripting documentation](https://redis.io/docs/latest/develop/programmability/eval-intro/) states: "Redis guarantees the script's atomic execution."

The [Redis programmability documentation](https://redis.io/docs/latest/develop/programmability/) says that in Redis 7 and beyond you can use Redis Functions to manage and run server-side scripts, while Lua with EVAL is the way for Redis 6.2 and below. On Redis 7 or later, load the INCR and EXPIRE logic as a function and call it with FCALL.

Third, budget the extra hop. Every request now makes one network round trip to the store before it reaches your service, including the requests the limiter admits.

Look up the in-datacenter round trip on the latency ladder at cogore.com/numbers and add it to every request's latency. The store also needs capacity above the sum of all limiter calls: if 10 servers each take 2,000 req/s (an assumed load), the store sees 20,000 limiter calls/s.

Fourth, plan for failover.

Don't assume a store that fails over keeps every recent increment. If counts come back too low, clients can briefly exceed the limit, so leave room in the backend limit for that overshoot.

With all four in place, a client sending 1,000 req/s through 10 servers gets about 100 req/s admitted, whichever server each request lands on.

## What happens when the rate limiter or its store fails?

When [a rate limiter or its store](https://cogore.com/blog/design-rate-limiter) fails, the limiter must either admit every request (fail-open) or reject every request (fail-closed), and each choice harms the protected backend in a different way.

Fail-open lets traffic through unchecked:

```text
fail-open: store is down, limiter admits all
client load:       2,000 req/s
backend capacity:  1,000 req/s
reaching backend:  2,000 req/s, so p99 and errors climb
```

The protection disappears exactly when the backend needs it.

Fail-closed does the opposite:

```text
fail-closed: store is down, limiter rejects all
reaching backend:  0 req/s, so the backend sits idle
users see:         errors on all 2,000 req/s
```

The backend's healthy and unused while users get errors, and the limiter becomes a single point of failure for the whole API.

Three mitigations reduce the damage, though none removes it:

- A short timeout on the store call means a slow store delays each request by a few milliseconds instead of stalling every request.
- A local fallback limiter on each server enforces a share of the global limit in process. With 4 servers and a 1,000 req/s limit, each fallback admits 250 req/s, approximately when traffic is uneven.
- A [circuit breaker](https://cogore.com/learn/circuit-breaker) around the store stops calling it after repeated failures and switches to the fallback at once.

Choose by consequence. Fail open when the backend can absorb the overflow or another layer protects it. Fail closed when the backend falls over under overload or costs money per call.

## What should a rate-limited client see and do?

A rate-limited client should see HTTP 429 with a Retry-After value, wait that long, and retry a capped number of times.

[RFC 6585](https://www.rfc-editor.org/rfc/rfc6585) says "The 429 status code indicates that the user has sent too many requests in a given amount of time ("rate limiting")." [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110) says the Retry-After header field "indicates how long the user agent ought to wait before making a follow-up request."

The RateLimit header fields are still an IETF draft, not an RFC: the [IETF datatracker](https://datatracker.ietf.org/doc/draft-ietf-httpapi-ratelimit-headers/) lists them as draft-ietf-httpapi-ratelimit-headers. X-RateLimit-* names are a long-used convention without a standard, so clients can't count on them.

Without a retry cap, a rejected spike grows. Assume every rejected request retries once per second, immediately.

```text
limit: 1,000 req/s     new load: 2,000 req/s
second 1: 2,000 offered, 1,000 admitted, 1,000 rejected
second 2: 2,000 new + 1,000 retried = 3,000 offered, 2,000 rejected
second 3: 2,000 new + 2,000 retried = 4,000 offered, 3,000 rejected
```

The limiter still admits 1,000 req/s, but the rejected backlog and the work spent answering 429s keep growing. Five steps stop it:

1. Send Retry-After on every 429. Without it, clients guess a delay, and the usual guess is zero.
2. Read Retry-After on the client and wait at least that long before the next attempt. Retrying sooner defeats the limit.
3. Back off with jitter: double the wait after each failure and add a random offset, so 1,000 clients that were rejected together don't return together.
4. Cap the retries at 3 to 5 attempts, then surface the error. The offered load should fall back toward 2,000 req/s instead of climbing.
5. Retry only what is safe to repeat. A request that changes state needs an [idempotency](https://cogore.com/learn/idempotency) key first.

## When does a system design rate limiting algorithm stop helping?

A system design rate limiting algorithm stops helping when the sum of all clients' traffic exceeds what the backend can answer, because it enforces a quota per key and doesn't bound total load.

```text
100 clients x 50 req/s each = 5,000 req/s admitted
backend capacity            = 1,000 req/s
excess                      = 4,000 req/s
```

Every client is within its limit, and the backend still saturates.

[Load shedding](https://cogore.com/learn/load-shedding) drops work by priority when the whole system is overloaded, so checkout requests survive while a low-priority report job is turned away.

[Backpressure](https://cogore.com/learn/backpressure) works between parts: it is a signal that tells a producer to slow down. A full queue that stops accepting writes is one example, and the producer feels the limit before the consumer collapses.

Capacity is the answer when the limit sits below real demand. If 1,500 req/s of legitimate traffic arrives and the database answers 1,000 req/s, a limiter only converts 500 req/s of real users into 429 responses.

In that case the part needs to scale, or a cache needs to absorb reads. Each tool has its own job:

- Rate limiter: fairness and quotas per key.
- Load shedder: survival when total load is too high.
- Backpressure: pacing between producers and consumers.
- Capacity: demand that is real and sustained.

## Frequently asked questions

### Which rate limiting algorithm should I use?

Match it to the traffic shape and to what the backend absorbs. A token bucket suits bursty clients when the backend can take a burst of bucket size, a leaky bucket suits a steady backend that tolerates queue wait, and a fixed or sliding window counter suits a strict quota per period.

### What separates token bucket from leaky bucket?

A token bucket spends saved tokens, so it passes a burst up to the bucket size with no added wait. A leaky bucket queues requests and drains them at a fixed rate, which smooths load and adds queue wait to p99.

### Why does a fixed window allow twice the limit?

The counter resets at each boundary, so a client can spend a full quota just before it and another just after. With a limit of 100 req/s, 100 requests at 0.9 s and 100 at 1.1 s all pass.

### Should a rate limiter fail open or fail closed?

Fail open if the backend can take unchecked load for the length of an outage. Fail closed if that load would saturate it, at the price of rejecting every client.

### Do I need Redis to rate limit across servers?

No. Any shared store that updates a counter atomically works, because every server must read and write one count per client. Redis is one such store, and the cost is a network hop on every request.

## What to do next

Every system design rate limiting algorithm you pick starts from one number: the capacity you protect.

**Today:** Find the capacity of the part that saturates first, such as a database that answers 1,000 req/s, and set the limit at or below it.

**This week:**
- Pick the algorithm by traffic shape: token bucket for bursty clients, leaky bucket for a steady backend that tolerates 200 ms of queue wait.
- Return 429 with Retry-After, and cap client retries.
- Decide fail-open or fail-closed in writing.

**This month:** Add load shedding or capacity wherever the sum of per-client limits exceeds what the backend answers.

When you want to try these numbers on a live board, play the [first Cogore level](https://cogore.com/play/signal-01) or open the [level map](https://cogore.com/map).

## Sources

[Designing Scalable Rate Limiting Systems: Algorithms…](https://arxiv.org/html/2602.11741) · [Throttle requests to your REST APIs for better throughput…](https://docs.aws.amazon.com/apigateway/latest/developerguide/api-gateway-request-throttling.html) · [Scaling your API with rate limiters](https://stripe.com/blog/rate-limiters) · [Module ngx_http_limit_req_module](https://nginx.org/en/docs/http/ngx_http_limit_req_module.html) · [INCR | Docs (Redis)](https://redis.io/docs/latest/commands/incr/) · [Scripting with Lua | Docs (Redis)](https://redis.io/docs/latest/develop/programmability/eval-intro/) · [Redis programmability | Docs (Redis)](https://redis.io/docs/latest/develop/programmability/) · [RFC 6585: Additional HTTP Status Codes](https://www.rfc-editor.org/rfc/rfc6585). Every other source is linked where the article cites it.
