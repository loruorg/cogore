---
description: How do you design a rate limiter step by step? Start with one counter, add a shared store, atomic updates and a 429 contract. Learn what fails at each one.
faq:
  - answer: A 429 Too Many Requests response (RFC 6585) tells one caller that it sent too many requests in a given time, while a 503 Service Unavailable response (RFC 9110) says the server cannot handle the request now. Use 429 for per-caller limits and 503 when the whole system sheds load.
    question: What is the difference between a 429 and a 503 response?
  - answer: "Retry-After takes either a delay in seconds or an HTTP date, per RFC 9110. A delay is a non-negative whole number such as 120. A date looks like Fri, 31 Dec 1999 23:59:59 GMT. A client that reads either form knows the earliest time to retry."
    question: What format does the Retry-After value take?
  - answer: You can build one in the Cogore sandbox, which is free and needs no account. Place a token bucket and a counter store on an empty board, then run it. The simulator is deterministic, so the same design always gives the same result.
    question: Can I try a rate limiter design on a board without an account?
image: /blog/design-rate-limiter/featured-cda08c7336d1.webp
image_alt: Illustration for How to design a rate limiter step by step
publishDate: "2026-12-20"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/design-rate-limiter#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q165194\",\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\",\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]}],\"datePublished\":\"2026-12-20\",\"description\":\"How do you design a rate limiter step by step? Start with one counter, add a shared store, atomic updates and a 429 contract. Learn what fails at each one.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A 429 Too Many Requests response (RFC 6585) tells one caller that it sent too many requests in a given time, while a 503 Service Unavailable response (RFC 9110) says the server cannot handle the request now. Use 429 for per-caller limits and 503 when the whole system sheds load.\"},\"name\":\"What is the difference between a 429 and a 503 response?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Retry-After takes either a delay in seconds or an HTTP date, per RFC 9110. A delay is a non-negative whole number such as 120. A date looks like Fri, 31 Dec 1999 23:59:59 GMT. A client that reads either form knows the earliest time to retry.\"},\"name\":\"What format does the Retry-After value take?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"You can build one in the Cogore sandbox, which is free and needs no account. Place a token bucket and a counter store on an empty board, then run it. The simulator is deterministic, so the same design always gives the same result.\"},\"name\":\"Can I try a rate limiter design on a board without an account?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1378386\",\"@type\":\"Thing\",\"description\":\"network traffic shaping and policing algorithm\",\"name\":\"Leaky bucket\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Leaky_bucket\",\"https://www.wikidata.org/wiki/Q1378386\",\"https://www.google.com/search?kgmid=/m/0425t7\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q97446087\",\"@type\":\"Thing\",\"description\":\"HTTP response status code\",\"name\":\"HTTP 429\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP_429\",\"https://www.wikidata.org/wiki/Q97446087\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q11135\",\"@type\":\"Thing\",\"description\":\"label used to identify a network interface of a computer or other network node\",\"name\":\"IP address\",\"sameAs\":[\"https://en.wikipedia.org/wiki/IP_address\",\"https://www.wikidata.org/wiki/Q11135\",\"https://www.google.com/search?kgmid=/m/03vms\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q364\",\"@type\":\"Organization\",\"description\":\"hosting service for software projects using Git\",\"name\":\"GitHub\",\"sameAs\":[\"https://en.wikipedia.org/wiki/GitHub\",\"https://www.wikidata.org/wiki/Q364\",\"https://www.google.com/search?kgmid=/m/04g0kcw\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q25633119\",\"@type\":\"Thing\",\"name\":\"Atomic operation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Atomic_operation\",\"https://www.wikidata.org/wiki/Q25633119\",\"https://www.google.com/search?kgmid=/g/11bc5gfszb\"]}],\"name\":\"How to design a rate limiter step by step\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/WUi_WiEuyA4MnaxkELkBcYQutA6fQ1fY.webp\"},\"url\":\"https://cogore.com/blog/design-rate-limiter\"},{\"@id\":\"https://cogore.com/blog/design-rate-limiter#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q165194\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Module ngx_http_limit_req_module (nginx.org)\",\"url\":\"https://nginx.org/en/docs/http/ngx_http_limit_req_module.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Module ngx_http_limit_req_module\",\"url\":\"http://nginx.org/en/docs/http/ngx_http_limit_req_module.html\"},{\"@type\":\"CreativeWork\",\"name\":\"INCR | Docs - Redis\",\"url\":\"https://redis.io/docs/latest/commands/incr/\"},{\"@type\":\"CreativeWork\",\"name\":\"Scripting with Lua | Docs - Redis\",\"url\":\"https://redis.io/docs/latest/develop/programmability/eval-intro/\"},{\"@type\":\"CreativeWork\",\"name\":\"Redis functions | Docs - Redis\",\"url\":\"https://redis.io/docs/latest/develop/programmability/functions-intro/\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 6585: Additional HTTP Status Codes\",\"url\":\"https://www.rfc-editor.org/rfc/rfc6585\"},{\"@type\":\"CreativeWork\",\"name\":\"Rate limits for the REST API - GitHub Docs\",\"url\":\"https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api\"},{\"@type\":\"CreativeWork\",\"name\":\"RateLimit header fields for HTTP (IETF HTTPAPI working group draft)\",\"url\":\"https://datatracker.ietf.org/doc/draft-ietf-httpapi-ratelimit-headers/\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9110: HTTP Semantics\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9110.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Scaling your API with rate limiters\",\"url\":\"https://stripe.com/blog/rate-limiters\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9110: HTTP Semantics\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9110\"},{\"@type\":\"CreativeWork\",\"name\":\"Cogore: learn system design by playing\",\"url\":\"https://cogore.com/\"},{\"@type\":\"CreativeWork\",\"name\":\"About Cogore\",\"url\":\"https://cogore.com/about\"}],\"dateModified\":\"2026-12-20\",\"datePublished\":\"2026-12-20\",\"description\":\"How do you design a rate limiter step by step? Start with one counter, add a shared store, atomic updates and a 429 contract. Learn what fails at each one.\",\"headline\":\"How to design a rate limiter step by step\",\"image\":\"https://api.birchseek.com/m/WUi_WiEuyA4MnaxkELkBcYQutA6fQ1fY.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/design-rate-limiter#webpage\"},\"keywords\":[\"design a rate limiter step by step\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/design-rate-limiter#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1378386\"},{\"@id\":\"https://www.wikidata.org/wiki/Q97446087\"},{\"@id\":\"https://www.wikidata.org/wiki/Q11135\"},{\"@id\":\"https://www.wikidata.org/wiki/Q364\"},{\"@id\":\"https://www.wikidata.org/wiki/Q25633119\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2928},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"rate-seeking algorithm\",\"name\":\"Exponential backoff\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Exponential_backoff\",\"https://www.wikidata.org/wiki/Q1417920\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - rate limiter
  - system design
  - token bucket
  - redis
  - load shedding
  - http 429
title: How to design a rate limiter step by step
---

**To design a rate limiter step by step, start with one in-process counter. Add a shared store when a second node splits the count, an atomic check-and-update when concurrent reads over-admit, protection for the limiter, a failure policy for store outages, and a 429 contract for clients. The limiter is itself a part that can saturate, so each step answers a failure at a stated load.**

Assume this at 02:47: login p99 is 6 s, and 3,000 counter checks/s reach a shared counter store that answers 2,000. The other 1,000 checks/s queue while the backend sits idle, because the limiter is the part that saturated.

That's the failure to plan for when you design a rate limiter step by step, in an interview or on a real API. After reading, you can build the limiter in six steps, each added because the last design failed at a stated load, and name what saturates at each one.

> **Key Takeaways**
> - A fixed window admits up to 2x the limit when a burst straddles a window boundary.
> - A read-then-write counter over-admits under concurrency until one atomic operation on the shared store does both.
> - Login should fail closed when the counter store is down, while public reads can fail open.
> - A rate limit caps one caller, while load shedding protects the system when every caller obeys.

## How do you design a rate limiter step by step?

A rate limiter is built in numbered steps, and each step exists because the previous design fails at a stated load. Every step uses one example: an API with a limit of 100 req/s per key behind a load balancer. The figures (100 req/s per key, up to 4 nodes) are assumptions chosen for the example.

![Illustration for How do you design a rate limiter step by step?](/blog/design-rate-limiter/image-1-bbdb270037ed.webp)

Decide two things before step 1: the key and where the check sits. An IP address key gives one limit to every user behind one NAT, and one caller with many addresses gets many limits. An API key or account id is a stronger key.

A gateway-only check misses internal service-to-service calls and partner paths that skip the gateway. Run the same check on every path that reaches the API.

Step 1 is to count in the memory of one app node. Keep a count per key for the current second and reject the request when the count passes 100.

NGINX's `limit_req` module is a documented single-node example. The [NGINX limit_req module documentation](https://nginx.org/en/docs/http/ngx_http_limit_req_module.html) says the limitation "is done using the 'leaky bucket' method", and it keys on a value you define, such as the client address.

Its `rate` sets the steady speed, and `burst` sets how many excess requests wait before NGINX rejects them. When step 1 works, one key sends 101 requests in a second: the first 100 return 200 and the 101st returns 429.

Add a second node, then a fourth, and the limit breaks. Each node counts alone, so every node sees only its share and reports that the key is within the limit.

```text
4 nodes x 100 req/s = 400 req/s admitted
limit per key       = 100 req/s
over-admit          = 400 - 100 = 300 req/s (4x the limit)
```

Step 2 is to move the counts to one shared store. Every node reads and updates one count per key in the store instead of its own memory.

When step 2 works, the same key sends 400 req/s spread over 4 nodes, and the store admits 100 req/s and rejects 300 req/s. Reading the count and writing it back as two calls still over-admits under concurrency, which step 3 fixes.

The limit now holds across nodes, and the load moves to the store. Each request costs one check, so the store receives as many checks per second as the API receives requests across all keys. Its capacity in checks per second is the next part to saturate, and step 4 sizes it.

You can build this same sequence on a board in the [rate limiter challenge](https://cogore.com/c/rate-limiter).

## Fixed window, sliding window, token bucket or leaky bucket: which fits?

Pick the algorithm by the failure you can't accept: a boundary burst, state that grows with the limit, or a fragile downstream. For the example's 100 req/s per key, the choice is a token bucket.

| Algorithm | State per key | Burst behavior | Fits |
| --- | --- | --- | --- |
| Fixed window | Counter + window id | Up to 2x at a boundary | Quota per day or month |
| Sliding window log | One timestamp per accepted request | None beyond the limit | Strict accuracy, low limits |
| Sliding window counter | Two counters + weighted sum | Small, approximate | Cheap and close to accurate |
| Token bucket | Token count + last-refill time | Up to bucket size, then average rate | Short bursts, steady average |
| Leaky bucket | Level or queue + last-leak time | Absorbed, output stays smooth | Fragile downstream |

A fixed window resets its counter at each boundary, so a caller can spend two windows' worth of quota across one boundary. With a limit of 100 per 60 s window:

```text
12:00:59  100 requests  window 12:00 counter = 100  all pass
12:01:00  100 requests  window 12:01 counter = 100  all pass
Passed in 2 s: 100 + 100 = 200 = 2x the limit
Every window counter still reads 100.
```

The sliding window log closes that gap by storing one timestamp per accepted request, up to 100 entries for a limit of 100, so state grows with the limit.

The sliding window counter keeps two counters and weights the previous window by how much of it still overlaps. It's cheap. It needs two counters per key and accepts an approximate count.

A [token bucket](https://cogore.com/learn) stores a token count and a last-refill time.

A token bucket admits a burst up to the bucket size, then holds callers to the refill rate. The cost is two numbers to tune (rate and bucket size) and a burst that reaches your backend at full speed.

Per [NGINX's limit_req documentation](http://nginx.org/en/docs/http/ngx_http_limit_req_module.html), with burst set, NGINX delays excess requests until their number passes the burst size, then rejects them. Adding nodelay serves requests within the burst at once instead of spacing them out. A leaky bucket costs added latency for queued requests.

The token bucket fits the example because it stores two values per key, needs no queue, and lets a client spend a short burst while the average stays at 100 req/s. Backpressure, load shedding and related concepts have their own pages in the [concept index](https://cogore.com/learn).

## Why does a shared counter admit more than the limit?

A shared counter admits more than the limit when two nodes read the same count before either one writes its update. Take the limit of 100 req/s with the count at 99:

```text
1. Node A reads count = 99. Room for one more.
2. Node B reads count = 99. Room for one more.
3. Node A writes 100 and admits its request.
4. Node B writes 100 and admits its request.
Result: 2 requests passed where 1 should.
```

With many concurrent callers, the overshoot grows with the number of overlapping check-and-update pairs. Step 3 is one atomic operation on the shared store, so the check and the update can't interleave.

The [Redis INCR page](https://redis.io/docs/latest/commands/incr/) calls the counter pattern "the most obvious thing you can do with Redis atomic increment operations."

The same page describes a rate limiter that pairs INCR with EXPIRE. It warns that if the client never runs EXPIRE after INCR, "the key will be leaked until we'll see the same IP address again."

Its fix is a Lua script sent with the EVAL command. The [Redis scripting docs](https://redis.io/docs/latest/develop/programmability/eval-intro/) say "Redis guarantees the script's atomic execution."

[Redis Functions](https://redis.io/docs/latest/develop/programmability/functions-intro/), which "became available in Redis 7," supplant EVAL and keep the code on the server.

For a token bucket, one script call does all of this:

```text
tokens, last = read(key)
tokens = min(capacity, tokens + (now - last) * rate)
if tokens >= 1: tokens = tokens - 1, allow
else: reject
write(key, tokens, now)
```

The cost is on the same scripting docs page: "all server activities are blocked during its entire runtime." A slow script stalls every other check, so the limiter itself can become the part that saturates.

## How to design a rate limiter step by step so it doesn't overload itself

A rate limiter doesn't overload itself when its own checks per second stay below what its counter store can answer. Every request makes one check against the shared store, so checks/s equals req/s.

When you design a rate limiter step by step, step 4 protects the limiter itself. It takes three moves. Assume the API takes 20,000 req/s and the store answers 10,000 checks/s.

First, size the limiter as a part and add up the checks before you add traffic:

```text
Load:             20,000 req/s x 1 check = 20,000 checks/s
Store capacity:   10,000 checks/s
Surplus:          20,000 - 10,000 = 10,000 checks/s queue every second
```

The queue grows, check latency climbs, and the p99 of every endpoint behind the limiter climbs with it. The backend sits idle, because the store saturates before the app nodes do.

Second, add a local pre-check. Give each node a small local token bucket and have it ask the store for tokens in batches of an assumed 10. Store checks fall 10x: 20,000 req/s becomes 2,000 checks/s, which is 20% of the store's 10,000.

Keep batches small. A node holding a large batch can spend it long after the caller has moved on.

Third, shard the keys across stores. With an assumed 4 stores, each takes 20,000 / 4 = 5,000 checks/s, under its 10,000 limit. A hot key still hashes to one shard, so all of its checks land on one store.

When step 4 works, store load sits near 2,000 checks/s with pre-checks or 5,000 checks/s per store with sharding, and check p99 stays flat as load rises.

### Which design is the cheaper one that still passes?

A per-node token bucket with a small global reconcile passes, and it costs less than a fully shared counter. Each node admits from its own bucket and syncs with the store in batches.

The over-admit is bounded: at most nodes x batch tokens are held unspent or spent before the reconcile. With 4 nodes x 10 tokens, that's 40 extra requests in the worst case.

Removing that error costs one store check per request: 20,000 checks/s against a store that answers 10,000, which is the saturated design again.

Build the sharded design and the cheaper one on the [rate limiter challenge board](https://cogore.com/c/rate-limiter), or on a free empty board in the [sandbox](https://cogore.com/sandbox), and compare store load and check p99.

## Should the check fail open or fail closed when the store is down?

The check should fail open (let requests through) for public reads and fail closed (reject them, or apply a strict local limit) for login. When you design a rate limiter step by step, step 5 sets that failure policy per endpoint.

| Endpoint | Behavior when the store is down | Cost and risk |
|---|---|---|
| Public read (product listing, search) | Fail open | The backend takes extra load for a short period. It has its own protection. |
| Login | Fail closed, or a strict local limit | Some real users get rejected or slowed. An open limiter would let a credential-stuffing run proceed with no limit. |

Blocking every read because a counter is down costs more than a short stretch of extra load. A login endpoint is the opposite case, because the limit is the only thing between a password list and your accounts.

Next, give the check a short timeout, well below the endpoint's own latency budget. Assume the login endpoint has a 300 ms budget and the check gets 20 ms. Without a timeout, every request waits on the dead store, and the limiter takes down the path it protects.

Then wrap the store call in a circuit breaker that counts timeouts. After an assumed 5 in a row, it opens, and for an assumed 10 s the check skips the store and applies the endpoint's rule at once. After that, it sends one trial call to see if the store is back.

The [concept index](https://cogore.com/learn) covers circuit breakers and backpressure in more detail.

What's the degraded mode? It's a local in-memory limit on each node. Assume login allows 5 attempts/min per key on each of 4 nodes. Nodes don't share counts, so an attacker can reach 4 x 5 = 20 attempts/min: looser than the shared limit, and far tighter than no limit.

## What should a client do after a 429?

A client that gets a 429 should wait as long as the server says, and when the server names no time, back off exponentially with random jitter. Step 6 writes that contract down for clients.

[RFC 6585](https://www.rfc-editor.org/rfc/rfc6585) defines the 429 Too Many Requests status, which "indicates that the user has sent too many requests in a given amount of time". The server states the wait in a Retry-After header.

[GitHub's REST API documentation](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) describes this pattern. When you exceed the primary limit, it returns a 403 or 429 and sets x-ratelimit-remaining to 0. You wait until the time in x-ratelimit-reset, or, if a retry-after header is present, for that many seconds.

```text
x-ratelimit-limit
x-ratelimit-remaining: 0
x-ratelimit-reset
retry-after
```

The IETF HTTPAPI working group is writing a standard for these headers. Its draft, ["RateLimit header fields for HTTP"](https://datatracker.ietf.org/doc/draft-ietf-httpapi-ratelimit-headers/), defines the fields RateLimit-Policy and RateLimit. While it remains a draft, the X-RateLimit-* headers are common practice.

Without jitter, clients turn a limit into a retry storm. Assume 100 callers are rejected in the same second and all retry at exactly 1 s:

```text
No jitter:   100 retries at t = 1.000 s -> 100 requests in one instant
             (the bucket has refilled almost nothing, so most are rejected again)
With jitter: delay = random(0, 1.000 s) -> 100 / 10 slots = 10 requests per 100 ms
```

Each failed attempt doubles the upper bound of the random delay, up to a cap.

Retried writes need an idempotency key: a unique ID the client sends with the request so the server can recognize a repeat and apply it once. Without one, a retry after a timeout can charge a card twice.

## When is the limit correct but the system still overloaded?

A correct limit still leaves a system overloaded when every caller obeys its limit but the sum of their traffic exceeds capacity. A rate limit caps how much one caller may send and is set in advance. Load shedding drops requests from any caller when total demand exceeds what the system can serve, and load triggers it.

Assume 1,000 callers each send their full 100 req/s, and the backend answers 20,000 req/s:

```text
1,000 callers x 100 req/s = 100,000 req/s admitted
Backend capacity (assumed) = 20,000 req/s
Excess                     = 80,000 req/s, with 0 limit violations
```

Queues grow and p99 climbs while the limiter reports nothing wrong. [Stripe's post on scaling an API](https://stripe.com/blog/rate-limiters) describes both layers.

For callers it names a "Request rate limiter" and a "Concurrent requests limiter". For the fleet it names a "Fleet usage load shedder" and a "Worker utilization load shedder".

A shedder ranks work. It drops the lowest-priority requests first and keeps capacity for the ones that matter, such as logins.

[Backpressure](https://cogore.com/learn) is the signal that tells callers to slow down. In this design, it's the 429 response with a wait time.

Run the full design, from per-caller limit to shedder, on the [rate limiter challenge](https://cogore.com/c/rate-limiter).

## Frequently asked questions

### What is the difference between a 429 and a 503 response?

A 429 answers one caller that exceeded its own limit. A 503 Service Unavailable response ([RFC 9110](https://www.rfc-editor.org/rfc/rfc9110)) says the server cannot handle the request now. Use 429 for per-caller limits and 503 when the whole system sheds load.

### What format does the Retry-After value take?

Retry-After takes either a delay in seconds or an HTTP date, per RFC 9110. A delay is a non-negative whole number such as 120. A date looks like Fri, 31 Dec 1999 23:59:59 GMT.

### Can I try a rate limiter design on a board?

Yes. Build the limiter and its counter store on an empty board in the sandbox, then run it.

## Design a rate limiter step by step on a board

To design a rate limiter step by step, run the design instead of only reading it. On a board, the limiter's own capacity shows up as a part that glows hot.

Place the counter store and push load above the checks per second it can answer, such as the assumed 3,000 checks/s against a store that answers 2,000. Then add local pre-checks or sharded keys, and compare the result with the cheaper per-node design, which accepts a small over-admit in exchange for fewer shared checks.

[Cogore is a free puzzle game](https://cogore.com/), and [its simulator is deterministic](https://cogore.com/about): the same design always gets the same result. Change one part, rerun, and the difference you see comes from that part.

[Play level 1](https://cogore.com/play/signal-01) to start. When you want the path after it, open the [level map](https://cogore.com/map) for the core path.

## Sources

[Module ngx_http_limit_req_module (nginx.org)](https://nginx.org/en/docs/http/ngx_http_limit_req_module.html) · [Module ngx_http_limit_req_module](http://nginx.org/en/docs/http/ngx_http_limit_req_module.html) · [INCR | Docs - Redis](https://redis.io/docs/latest/commands/incr/) · [Scripting with Lua | Docs - Redis](https://redis.io/docs/latest/develop/programmability/eval-intro/) · [Rate limits for the REST API - GitHub Docs](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) · [Scaling your API with rate limiters](https://stripe.com/blog/rate-limiters) · [RFC 9110: HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110) · [RFC 9110: HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110.html). Every other source is linked where the article cites it.

Facts checked on 17 December 2026 against 13 sources.
