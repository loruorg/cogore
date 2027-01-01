---
description: "Token bucket vs leaky bucket: a token bucket passes a burst up to its capacity, a leaky bucket queues or drops it. Learn which fits your backend and size it."
faq:
  - answer: Neither wins everywhere. Pick a token bucket when the protected part can absorb a short burst and callers value low latency. Pick a leaky bucket as a queue when the part needs a steady rate and callers can wait. Under a long overload, both must drop requests.
    question: Which is better for API rate limiting, a token bucket or a leaky bucket?
  - answer: You can use both algorithms together as a design option. A token bucket at the edge can enforce client quotas, and a leaky bucket queue can sit in front of one fragile part. The token bucket suits callers who value low latency, and the queue suits a part that needs a steady rate and callers who can wait.
    question: Can you use both algorithms together?
  - answer: "When a limiter's shared store is down, it must either fail closed to protect the part or fail open to keep callers served. Failing closed protects the part but rejects good requests. Failing open keeps callers served but lets unlimited load reach the part."
    question: Should a limiter fail open or closed when its shared store is down?
image: /blog/token-bucket-vs-leaky-bucket/featured-d5e6d9b87c85.webp
image_alt: Illustration for Token bucket or leaky bucket for a fragile part?
publishDate: "2026-12-12"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/token-bucket-vs-leaky-bucket#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1378386\",\"@type\":\"Thing\",\"description\":\"network traffic shaping and policing algorithm\",\"name\":\"Leaky bucket\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Leaky_bucket\",\"https://www.wikidata.org/wiki/Q1378386\",\"https://www.google.com/search?kgmid=/m/0425t7\"]}],\"dateModified\":\"2027-01-01\",\"datePublished\":\"2026-12-12\",\"description\":\"Token bucket vs leaky bucket: a token bucket passes a burst up to its capacity, a leaky bucket queues or drops it. Learn which fits your backend and size it.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Neither wins everywhere. Pick a token bucket when the protected part can absorb a short burst and callers value low latency. Pick a leaky bucket as a queue when the part needs a steady rate and callers can wait. Under a long overload, both must drop requests.\"},\"name\":\"Which is better for API rate limiting, a token bucket or a leaky bucket?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"You can use both algorithms together as a design option. A token bucket at the edge can enforce client quotas, and a leaky bucket queue can sit in front of one fragile part. The token bucket suits callers who value low latency, and the queue suits a part that needs a steady rate and callers who can wait.\"},\"name\":\"Can you use both algorithms together?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"When a limiter's shared store is down, it must either fail closed to protect the part or fail open to keep callers served. Failing closed protects the part but rejects good requests. Failing open keeps callers served but lets unlimited load reach the part.\"},\"name\":\"Should a limiter fail open or closed when its shared store is down?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q386456\",\"@type\":\"Thing\",\"description\":\"scheduling algorithm for network transmissions\",\"name\":\"Token bucket\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Token_bucket\",\"https://www.wikidata.org/wiki/Q386456\",\"https://www.google.com/search?kgmid=/m/046lg1\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\",\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q97446087\",\"@type\":\"Thing\",\"description\":\"HTTP response status code\",\"name\":\"HTTP 429\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP_429\",\"https://www.wikidata.org/wiki/Q97446087\"]}],\"name\":\"Token bucket or leaky bucket for a fragile part?\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/xr2vWwSgwJQyAUbUPH1L1UF0QuYfihrz.webp\"},\"url\":\"https://cogore.com/blog/token-bucket-vs-leaky-bucket\"},{\"@id\":\"https://cogore.com/blog/token-bucket-vs-leaky-bucket#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1378386\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Module ngx_http_limit_req_module\",\"url\":\"https://nginx.org/en/docs/http/ngx_http_limit_req_module.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Local rate limit - Envoy documentation\",\"url\":\"https://www.envoyproxy.io/docs/envoy/latest/configuration/http/http_filters/local_rate_limit_filter\"},{\"@type\":\"CreativeWork\",\"name\":\"Throttle requests to your REST APIs for better throughput in API Gateway\",\"url\":\"https://docs.aws.amazon.com/apigateway/latest/developerguide/api-gateway-request-throttling.html\"},{\"@type\":\"CreativeWork\",\"name\":\"RateLimit header fields for HTTP (draft-ietf-httpapi-ratelimit-headers)\",\"url\":\"https://datatracker.ietf.org/doc/draft-ietf-httpapi-ratelimit-headers/\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 6585: Additional HTTP Status Codes\",\"url\":\"https://www.rfc-editor.org/rfc/rfc6585\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9110: HTTP Semantics\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9110\"},{\"@type\":\"CreativeWork\",\"name\":\"Cogore: learn system design by playing\",\"url\":\"https://cogore.com/\"}],\"dateModified\":\"2027-01-01\",\"datePublished\":\"2026-12-12\",\"description\":\"Token bucket vs leaky bucket: a token bucket passes a burst up to its capacity, a leaky bucket queues or drops it. Learn which fits your backend and size it.\",\"headline\":\"Token bucket or leaky bucket for a fragile part?\",\"image\":\"https://api.birchseek.com/m/xr2vWwSgwJQyAUbUPH1L1UF0QuYfihrz.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/token-bucket-vs-leaky-bucket#webpage\"},\"keywords\":[\"token bucket vs leaky bucket\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/token-bucket-vs-leaky-bucket#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q386456\"},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\"},{\"@id\":\"https://www.wikidata.org/wiki/Q97446087\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1598},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"email\":\"contact@cogore.com\",\"image\":{\"@id\":\"https://cogore.com/#logo\"},\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]}],\"legalName\":\"Internet Technology Services LLC\",\"logo\":{\"@id\":\"https://cogore.com/#logo\",\"@type\":\"ImageObject\",\"contentUrl\":\"https://cogore.com/icons/chip-512.png\",\"url\":\"https://cogore.com/icons/chip-512.png\"},\"name\":\"Cogore\",\"sameAs\":[\"https://github.com/zhom/cogore\"],\"url\":\"https://cogore.com/\"}]}"
tags:
  - rate limiting
  - token bucket
  - leaky bucket
  - system design
  - backpressure
  - redis
title: Token bucket or leaky bucket for a fragile part?
updatedDate: "2027-01-01"
---

**In token bucket vs leaky bucket, the deciding question is whether the part behind the limiter can take a burst or needs a steady rate. A token bucket spends tokens: it passes a burst up to its capacity, then holds the refill rate. A leaky bucket spends time: it drains work at a fixed rate, queueing the burst as delay or dropping it as a meter.**

When 2,000 req/s reach a database that answers 1,000 req/s, the extra 1,000 req/s must wait or be refused, so you [add a limiter](https://cogore.com/blog/design-rate-limiter). The algorithm you pick decides whether that database and its callers see a spike that passes through, a wait or a rejection.

By the end, you'll be able to size a bucket from the part's capacity, predict the wait or drop count for a burst, and choose a response and a state store.

> **Key Takeaways**
> - In a queue-style leaky bucket, the worst-case wait equals queue depth divided by drain rate.
> - A token bucket's capacity is the burst the backend actually receives, so size it to what the part can absorb.
> - A token bucket caps request starts per second, so it doesn't replace a concurrency limit.
> - Across many instances, make the read-modify-write on bucket state atomic, or two nodes spend the same token.

## Token bucket vs leaky bucket: how do they differ?

A [token bucket](https://cogore.com/learn/token-bucket) passes a burst, a queue-style leaky bucket delays it, and a meter-style leaky bucket drops it.

| | Token bucket | Leaky bucket as queue | Leaky bucket as meter |
| --- | --- | --- | --- |
| What a request spends | One token | One queue slot | Room in the bucket |
| Burst behavior | Passes up to capacity | Absorbed, then released at the drain rate | Passes up to bucket depth |
| Output rate | Burst, then refill rate | Constant drain rate | Burst, then leak rate |
| Added latency | None | Up to queue depth ÷ drain rate | None |
| On overload | Rejects | Delays, rejects when the queue is full | Rejects |
| Pick it when | Backend takes a burst | Backend needs a steady rate | Same as a token bucket |

[NGINX's limit_req page](https://nginx.org/en/docs/http/ngx_http_limit_req_module.html) says it limits request rate with the leaky bucket method. Its burst setting works as a queue: "Excessive requests are delayed until their number exceeds the maximum burst size in which case the request is terminated with an error."

The page adds that if delay is not desired, you use the nodelay parameter, which passes the excess through instead.

[AWS's API Gateway throttling page](https://docs.aws.amazon.com/apigateway/latest/developerguide/api-gateway-request-throttling.html) names the token bucket algorithm, and says that the burst is the maximum bucket size.

[Envoy's local rate limit filter](https://www.envoyproxy.io/docs/envoy/latest/configuration/http/http_filters/local_rate_limit_filter) also applies a token bucket, set with max_tokens, tokens_per_fill and fill_interval.

## Token bucket vs leaky bucket: which fails first under a burst?

Under a burst, a token bucket fails first at the backend, and a leaky bucket fails first at the caller. Assume the database answers 1,000 req/s, the limiter sustains 800 req/s, and 1,500 requests arrive within 100 ms after an idle period.

| In the 100 ms window | Token bucket | Leaky bucket (queue) |
| --- | --- | --- |
| Reaches the backend | 480 | 80 |
| Held in queue | 0 | 400 |
| Rejected | 1,020 | 1,020 |
| Worst-case wait | none | 0.5 s |

```text
Token bucket: capacity 400, refill 800 tokens/s, full after idle
Passed    = 400 + 800 x 0.1 = 480
Rejected  = 1,500 - 480 = 1,020
Backend   = 480 / 0.1 s = 4,800 req/s (it answers 1,000 req/s)
Long-run average = refill rate = 800 req/s
```

```text
Leaky bucket as queue: drain 800 req/s, depth 400
Released  = 800 x 0.1 = 80
Queued    = 400
Dropped   = 1,500 - 80 - 400 = 1,020
Backend   = 800 req/s at most
Worst wait = 400 / 800 = 0.5 s
```

Both limiters average 800 req/s over time, but the token bucket's instantaneous rate reaches 4,800 req/s. Here the database answers 1,000 x 0.1 = 100 requests per 100 ms, and 480 get through.

A [token bucket](https://cogore.com/learn/token-bucket) in front of a fragile part protects nothing when its capacity exceeds what that part can absorb in one burst.

The leaky bucket keeps the backend at 800 req/s or less. Callers pay with up to 0.5 s of waiting, then with drops.

The 80 released ignores queue space freed during the window, so real drops run slightly lower.

## How do you size capacity and refill rate for a fragile part?

To size a token bucket for a fragile part, set the refill rate below what the part answers per second and set the capacity to the burst the part can absorb at once.

The refill rate is the sustained rate. Start from what the part can answer, then subtract other traffic and headroom.

Assume a database answers 1,000 req/s, background jobs send 150 req/s, and you keep 20% headroom (200 req/s):

```text
refill = 1,000 - 150 - 200 = 650 tokens/s
```

Capacity is the burst allowance. It equals the extra requests the part can queue or absorb without breaching its latency target.

A larger capacity means a bigger burst reaches the part. A bucket larger than that margin passes a burst the part can't take.

A concurrency limit caps requests in flight. A token bucket caps request starts per second. That's not the same guard, so under a token bucket alone, slow requests can still pile up.

The limiter is the first layer. [Backpressure](https://cogore.com/learn/backpressure) tells the producer to slow down, and [load shedding](https://cogore.com/learn/load-shedding) drops work when the part is saturated.

A [circuit breaker](https://cogore.com/learn/circuit-breaker) stops calls to a part that is failing.

## What does the client see when the limiter says no?

A rejected request reaches the client as an HTTP response, and the client uses it to decide when to send the request again.

[RFC 6585](https://www.rfc-editor.org/rfc/rfc6585) defines status 429, which "indicates that the user has sent too many requests in a given amount of time ("rate limiting")."

[RFC 9110](https://www.rfc-editor.org/rfc/rfc9110) defines the Retry-After header, which "indicates how long the user agent ought to wait before making a follow-up request." Its value is a delay in seconds or an HTTP date.

A 429 with no Retry-After leaves the client to guess. If the refill rate is 650 tokens/s and the bucket is empty, the next token arrives after 1 / 650 s, about 1.5 ms.

A client that retries at once spends the token a new request needed, so the rejected load comes back as extra load. Clients that honor Retry-After spread that load out.

Retries are one of the [system design concepts](https://cogore.com/learn) to read next.

The IETF HTTP API working group's draft, [draft-ietf-httpapi-ratelimit-headers](https://datatracker.ietf.org/doc/draft-ietf-httpapi-ratelimit-headers/), is an Internet-Draft and not an RFC. Its abstract says it "defines the RateLimit-Policy and RateLimit HTTP header fields for servers to advertise their quota policies and the current service limits."

## Where does bucket state live across many instances?

Bucket state lives in one shared store when you need a single exact limit, and in each node's memory when an approximate limit is enough.

A bucket is two values: a token count and a last-refill timestamp. If two nodes read the same count and both subtract one, one token is spent twice.

The read, the refill math and the write must run as one atomic step. Otherwise the limit isn't exact.

The two designs trade off like this:

- Shared store: one network round trip on every request, and a new dependency of the request path. If it's down, you must pick between allowing and refusing traffic.

- Per-node limits of total / N: no round trip. They drift when traffic is uneven across nodes or when the node count changes.

To pick a board and test either design, open the [level map](https://cogore.com/map) or the [challenges page](https://cogore.com/challenges).

## Frequently asked questions

### Which is better for API rate limiting, a token bucket or a leaky bucket?

In token bucket vs leaky bucket, neither wins everywhere. Pick a token bucket when the protected part can absorb a short burst and callers value low latency, and a leaky bucket as a queue when the part needs a steady rate and callers can wait. Under a long overload, both must drop requests.

### Can you use both algorithms together?

Yes, as a design option. A token bucket at the edge can enforce client quotas, and a leaky bucket queue can sit in front of one fragile part.

### Should a limiter fail open or closed when its shared store is down?

There's no free choice. Failing closed protects the part but rejects good requests. Failing open keeps callers served but lets unlimited load reach the part.

## Watch a part saturate on a board

Build the comparison on a board instead of a whiteboard. On [Cogore's board](https://cogore.com/), push more traffic at a part than it can answer, and the busy part glows hot and slows down, which shows you where a limiter fails.

For token bucket vs leaky bucket, test three settings in turn:

- A refill below what the part answers.
- A capacity sized to the burst it can absorb.
- A queue or a drop, depending on whether callers can wait.

To start, [play level 1](https://cogore.com/play/signal-01).

## Sources

[Module ngx_http_limit_req_module](https://nginx.org/en/docs/http/ngx_http_limit_req_module.html) · [Throttle requests to your REST APIs for better throughput…](https://docs.aws.amazon.com/apigateway/latest/developerguide/api-gateway-request-throttling.html) · [Local rate limit - Envoy documentation](https://www.envoyproxy.io/docs/envoy/latest/configuration/http/http_filters/local_rate_limit_filter) · [RFC 6585: Additional HTTP Status Codes](https://www.rfc-editor.org/rfc/rfc6585) · [RFC 9110: HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110) · [RateLimit header fields for HTTP…](https://datatracker.ietf.org/doc/draft-ietf-httpapi-ratelimit-headers/) · [Cogore: learn system design by playing](https://cogore.com/)
