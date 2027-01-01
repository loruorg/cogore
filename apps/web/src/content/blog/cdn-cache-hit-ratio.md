---
description: What CDN cache hit ratio does a design need? Use h = 1 - origin capacity / client req/s. Learn the system design CDN cache hit ratio math, then fix misses.
faq:
  - answer: It depends on the workload and on how fresh content must be. Static assets with long TTLs can reach a high ratio, while personalized HTML and API GETs often cannot. Compute the minimum ratio your origin capacity needs first, then set a target per content type.
    question: What is a good CDN cache hit ratio?
  - answer: Request hit ratio counts responses served from cache, and byte hit ratio counts the bytes in them. Say 900 of 1,000 requests are 10 KB hits and 100 are 10 MB misses. The request ratio is 90%, but only 9 MB of 1,009 MB came from cache, a byte ratio of about 0.9%.
    question: What is the difference between request hit ratio and byte hit ratio?
  - answer: "Cache-Control: no-cache does not stop storage, since the directive allows storage but requires revalidation before reuse. RFC 9111 says a cache must not use such a response for another request without forwarding it for validation and receiving a successful response. A revalidated response can still avoid a full origin transfer."
    question: "Does Cache-Control: no-cache stop a CDN from caching a response?"
image: /blog/cdn-cache-hit-ratio/featured-d38bcb80c544.webp
image_alt: "Illustration for System design CDN cache hit ratio: How to size it"
publishDate: "2026-11-12"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/cdn-cache-hit-ratio#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q72588\",\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2932502\",\"@type\":\"Thing\",\"description\":\"HTTP header for cache controlling\",\"name\":\"Cache-Control\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q2932502\",\"https://www.google.com/search?kgmid=/g/122dl2nl\"]}],\"dateModified\":\"2027-01-01\",\"datePublished\":\"2026-11-12\",\"description\":\"What CDN cache hit ratio does a design need? Use h = 1 - origin capacity / client req/s. Learn the system design CDN cache hit ratio math, then fix misses.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"It depends on the workload and on how fresh content must be. Static assets with long TTLs can reach a high ratio, while personalized HTML and API GETs often cannot. Compute the minimum ratio your origin capacity needs first, then set a target per content type.\"},\"name\":\"What is a good CDN cache hit ratio?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Request hit ratio counts responses served from cache, and byte hit ratio counts the bytes in them. Say 900 of 1,000 requests are 10 KB hits and 100 are 10 MB misses. The request ratio is 90%, but only 9 MB of 1,009 MB came from cache, a byte ratio of about 0.9%.\"},\"name\":\"What is the difference between request hit ratio and byte hit ratio?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Cache-Control: no-cache does not stop storage, since the directive allows storage but requires revalidation before reuse. RFC 9111 says a cache must not use such a response for another request without forwarding it for validation and receiving a successful response. A revalidated response can still avoid a full origin transfer.\"},\"name\":\"Does Cache-Control: no-cache stop a CDN from caching a response?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q673213\",\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\",\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q517410\",\"@type\":\"Thing\",\"description\":\"optional component of a URI, typically used to provide structured key-value parameters\",\"name\":\"Query string\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Query_string\",\"https://www.wikidata.org/wiki/Q517410\",\"https://www.google.com/search?kgmid=/m/035dqs\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q991293\",\"@type\":\"Thing\",\"description\":\"mechanism for the temporary storage (caching) of web documents\",\"name\":\"Web cache\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Web_cache\",\"https://www.wikidata.org/wiki/Q991293\",\"https://www.google.com/search?kgmid=/m/028hd6\"]}],\"name\":\"System design CDN cache hit ratio: How to size it\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/u8nOjaJ_FBg3SSUE768YdnmNXprfdY6e.webp\"},\"url\":\"https://cogore.com/blog/cdn-cache-hit-ratio\"},{\"@id\":\"https://cogore.com/blog/cdn-cache-hit-ratio#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q72588\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2932502\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"RFC 9111: HTTP Caching\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9111\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 5861: HTTP Cache-Control Extensions for Stale Content\",\"url\":\"https://www.rfc-editor.org/rfc/rfc5861\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9110: HTTP Semantics\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9110\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 8246: HTTP Immutable Responses\",\"url\":\"https://www.rfc-editor.org/rfc/rfc8246\"},{\"@type\":\"CreativeWork\",\"name\":\"About | Cogore\",\"url\":\"https://cogore.com/about\"}],\"dateModified\":\"2027-01-01\",\"datePublished\":\"2026-11-12\",\"description\":\"What CDN cache hit ratio does a design need? Use h = 1 - origin capacity / client req/s. Learn the system design CDN cache hit ratio math, then fix misses.\",\"headline\":\"System design CDN cache hit ratio: How to size it\",\"image\":\"https://api.birchseek.com/m/u8nOjaJ_FBg3SSUE768YdnmNXprfdY6e.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/cdn-cache-hit-ratio#webpage\"},\"keywords\":[\"system design CDN cache hit ratio\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/cdn-cache-hit-ratio#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q673213\"},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\"},{\"@id\":\"https://www.wikidata.org/wiki/Q517410\"},{\"@id\":\"https://www.wikidata.org/wiki/Q991293\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":3215},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"email\":\"contact@cogore.com\",\"image\":{\"@id\":\"https://cogore.com/#logo\"},\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]}],\"legalName\":\"Internet Technology Services LLC\",\"logo\":{\"@id\":\"https://cogore.com/#logo\",\"@type\":\"ImageObject\",\"contentUrl\":\"https://cogore.com/icons/chip-512.png\",\"url\":\"https://cogore.com/icons/chip-512.png\"},\"name\":\"Cogore\",\"sameAs\":[\"https://github.com/zhom/cogore\"],\"url\":\"https://cogore.com/\"}]}"
tags:
  - cdn
  - caching
  - system design
  - cache hit ratio
  - origin capacity
  - ttl
title: "System design CDN cache hit ratio: How to size it"
updatedDate: "2027-01-01"
---

**A system design CDN cache hit ratio is hits divided by requests (bytes give a second measure), and the number a design needs is the lowest ratio that keeps the origin under capacity. Origin req/s = client req/s x (1 - hit ratio), so the required ratio = 1 - origin capacity / client req/s. The right target depends on the workload (assets, HTML, API GETs, video) and on freshness.**

Suppose an interview prompt gives you 10,000 req/s, an origin that handles 2,500 req/s and a latency target, and asks what system design CDN cache hit ratio the design needs. At 80%, the origin sees 2,000 req/s. At 75%, it sees 2,500 req/s, right at its limit.

This is for students and engineers sizing a CDN in an interview or a real design review. The arithmetic below computes the minimum ratio, sorts misses by cause, and sets TTLs, cache keys and tiers to reach that ratio.

> **Key Takeaways**
> - Request and byte hit ratios diverge when small objects hit and large ones miss.
> - Once over 1% of requests miss, p99 follows the miss path; the average hides it.
> - A shield and request collapsing cut origin load but leave the edge hit ratio unchanged.
> - Fix fragmented cache keys before paying for more cache capacity.

## What is CDN cache hit ratio, by requests and by bytes?

CDN cache hit ratio is the share of traffic a CDN answers from its cache instead of the origin, counted either in requests or in bytes. Request hit ratio is cache hits divided by total requests. Byte hit ratio is bytes served from cache divided by total bytes served.

![Illustration for What is CDN cache hit ratio, by requests and by bytes?](/blog/cdn-cache-hit-ratio/image-1-7abaef2d3347.webp)

The request version is cache hits divided by total requests, times 100. The byte version swaps requests for bytes, and the two can disagree badly.

Assume a workload of 1,000 requests. 900 ask for 10 KB objects and all hit. 100 ask for 5 MB objects and all miss.

```text
request hit ratio = 900 / 1,000 = 90%

bytes from cache  = 900 x 10 KB = 9,000 KB = 9 MB
bytes from origin = 100 x 5 MB  = 500 MB
byte hit ratio    = 9 MB / (9 MB + 500 MB) = 9 / 509 = about 1.8%
```

The request ratio sets how many requests reach the origin: 100 of 1,000, so 10% of client req/s. The byte ratio sets origin egress and bandwidth: 500 MB left the origin while the cache served 9 MB.

The standard meaning of a hit comes from HTTP caching. [RFC 9111](https://www.rfc-editor.org/rfc/rfc9111) is the current HTTP caching specification and states that it "obsoletes RFC 7234." It says "a cache MUST NOT reuse a stored response unless" its listed conditions hold. In those terms, a hit is a stored response that was reused.

Before you compare numbers from two CDNs, check four things in each vendor's documentation:

- whether the metric counts requests or bytes
- how it classifies a revalidation
- how it classifies a stale response
- how it classifies a hit at a shield tier

Two vendors can report "90%" and mean different things. [Cogore's concept pages](https://cogore.com/learn) define the cache term behind hit ratio.

## How do you size a design from the system design CDN cache hit ratio?

You size a design from the CDN cache hit ratio by working backward: take client traffic and origin capacity, solve for the lowest ratio that fits, then check that the latency target survives the misses.

Only misses reach the origin, so the origin's load follows one formula:

```text
origin req/s = client req/s x (1 - hit ratio)
```

At 2,000 client req/s, a 90% hit ratio sends 200 req/s to the origin and 85% sends 300 req/s. A 5-point drop adds 50% more origin load.

Run the formula the other way to find the minimum ratio:

```text
h >= 1 - capacity / client req/s
```

If the origin answers 1,000 req/s and clients send 2,000 req/s, h must be at least 50%. That's the break-even point. With a 70% utilization ceiling (700 req/s usable), h must be at least 65%.

Headroom is a design choice. A higher ceiling saves origin cost but leaves no room for spikes or extra misses. A lower ceiling costs more origin capacity or demands a higher ratio.

The latency check uses a blended average:

```text
expected latency = h x hit latency + (1 - h) x miss latency
```

Take the hit and miss rungs from the Cogore latency ladder at cogore.com/numbers. For the arithmetic, assume a hit takes 10 ms and a miss takes 200 ms. At h = 90% the average is 0.9 x 10 + 0.1 x 200 = 29 ms.

The average hides the tail. Once more than 1% of requests miss, the 99th percentile request is a miss, so p99 sits near the miss latency (about 200 ms here) while the average looks fine. To put p99 on the hit path, misses must stay under 1%, which means h above 99%.

Work the board in this order:

1. Write down client req/s. Use the peak you must serve, not the daily average.

2. Set origin capacity with headroom. Take the req/s the origin answers and multiply by your utilization ceiling. Picking 100% leaves nothing for a spike.

3. Solve for the required ratio with h >= 1 - usable capacity / client req/s.

4. Check latency. Compute the blended average, then check whether more than 1% of requests miss. If they do, test your p99 target against the miss latency.

5. Choose TTLs, cache keys and tiers. Each one changes the hit ratio, so set them to reach the number from step 3.

In the 2,000 req/s example, a ratio of at least 50% clears the origin. A p99 target set below the miss latency needs a much higher one.

## Why do CDN cache misses happen, and what fixes each?

CDN cache misses fall into five types (cold, expired, eviction, uncacheable and fragmented keys), each with its own cause, fix and price, so you choose the fix by the type you measure.

| Miss type | Cause | Fix | Cost of the fix |
|---|---|---|---|
| Cold | First request for a key at an edge | Warm the cache or add a cache tier | Extra origin or prefetch traffic |
| Expired (TTL) | The object's freshness lifetime ended | Longer TTL, stale-while-revalidate, stale-if-error, conditional revalidation | A staleness window |
| Capacity or eviction | The working set is larger than the cache, so entries leave before reuse | More cache capacity or fewer distinct objects | Money, and no gain if the working set is a long tail |
| Uncacheable | no-store, private, no-cache or Set-Cookie on the response | Split cacheable from per-user content, use s-maxage for shared caches | Design work, and the risk of caching private data |
| Key fragmentation | Query strings, cookies and Vary split one object into many keys | Normalize and allowlist query parameters, drop irrelevant cookies from the key, limit Vary values | A wrong variant served if a dropped parameter changes the response |

Expired misses have standard tools. [RFC 5861](https://www.rfc-editor.org/rfc/rfc5861), "HTTP Cache-Control Extensions for Stale Content", defines stale-while-revalidate and stale-if-error. They let an edge answer from a stale copy while it refreshes in the background or while the origin is failing.

Uncacheable misses often come from directive names that mislead. [RFC 9111](https://www.rfc-editor.org/rfc/rfc9111) says a no-cache response must not be reused "without forwarding it for validation and receiving a successful response", so a cache may store it but must revalidate. Only no-store forbids storing.

RFC 9111 describes private as marking a response that is "intended for a single user", so a shared cache skips it. For a shared cache, s-maxage overrides max-age.

Fragmented keys come from Vary, cookies and query strings. [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110) says Vary describes request parts that "might influence the origin server's process for selecting the content of this response". Each distinct value of a listed header, and each distinct query string, can become a separate stored entry.

If `?utm_source=a` and `?utm_source=b` return the same page, they fill the cache with copies, and the first request for each copy misses. The risk runs the other way too: strip a parameter such as `?lang=` from the key and users get the wrong language.

Fingerprinted assets avoid revalidation entirely. [RFC 8246](https://www.rfc-editor.org/rfc/rfc8246) defines immutable as a way for servers to "identify resources that will not be updated during their freshness lifetime". A file like `app.3f9c1.js` then avoids revalidation misses. The cost is that a new URL is the only way to change the file.

Capacity and fragmentation look alike on a dashboard, but they respond differently. More cache space fixes eviction when a small set of keys is hot. It won't help a long tail of keys that rarely repeat, or one object split across many keys.

## What is a good system design CDN cache hit ratio, and when does a cache stop helping?

A good CDN cache hit ratio is the lowest one your origin capacity allows for each workload, and it differs between static assets, HTML, API GETs and video segments because each tolerates a different amount of staleness.

| Workload | What limits the ratio | Freshness trade-off |
| --- | --- | --- |
| Static assets | Object count and TTL | Long TTL is safe if file names change on deploy |
| HTML | Personalization | Short TTL, or bypass for signed-in users |
| API GETs | Key variety (parameters, headers) | Short TTL keeps data current, lowers the ratio |
| Video segments | Segment size and popularity | Segments rarely change, so size and the popularity curve decide |

Set each workload's system design CDN cache hit ratio target with the capacity formula: origin req/s = client req/s x (1 - hit ratio).

Two shapes of traffic explain most results. In a skewed workload, a small share of keys takes most requests. A small cache holds that hot set, and the ratio is high.

In a long tail or a fragmented key space, most keys repeat rarely. Extra capacity then stores objects that nobody requests again, and the ratio stays flat.

If doubling capacity wouldn't move the ratio, the keys are the problem. Fix them first: drop query parameters that don't change the response, and normalize `Vary` and cookies.

TTL ties the ratio to freshness. [RFC 9111](https://www.rfc-editor.org/rfc/rfc9111) says a cache "can calculate the freshness lifetime (denoted as freshness_lifetime) of a response by evaluating the following rules and using the first match". A longer freshness lifetime keeps an object servable for longer, so the ratio rises. The window in which a client can see an outdated copy grows by the same amount.

A small cache suits skewed traffic with few distinct keys, such as fingerprinted static assets or a popular video's segments. Size it to the hot set.

Query-string-heavy API GETs and personalized HTML need key cleanup before capacity. Fewer distinct keys raise their ratio more than more storage does. The [caching concept pages](https://cogore.com/learn) show both traffic shapes on a board.

## Do tiered caching and request collapsing raise the hit ratio?

Tiered caching and request collapsing cut what the origin sees, but neither raises the edge hit ratio. A shield tier is one extra cache layer between the [edge caches](https://cogore.com/blog/cdn-vs-edge-caching-difference) and the origin. Request collapsing merges simultaneous misses for one key into a single upstream request.

Suppose 50 edge locations all miss the same new object within one second.

```text
No shield, no collapsing:  50 edge misses -> up to 50 origin requests
Shield with collapsing:    50 edge misses -> 50 shield requests -> 1 origin request
Origin load removed:       49 of 50 requests = 98%
```

Collapsing lets the first miss travel upstream while the other requests for that key wait for its response. The cost is latency: a waiting request pays the full origin round trip, and a slow origin response holds every collapsed request.

If the origin takes 2 s for that object, all 50 callers wait about 2 s. Without collapsing, 49 of them would have started their own 2 s fetch in parallel.

The edge still records 50 misses in that example, so the edge hit ratio is 0 of 50 either way. The shield raises origin offload, which is the number your capacity math needs. On a miss it adds a hop: edge to shield to origin.

Check how your CDN reports a shield hit. If the dashboard counts it as a hit, the reported ratio rises while the edge's own answers stay the same. Keep shield hits and edge hits as separate counts.

These layers change nothing, or make things slower, in three cases:

- A long tail of unique keys. Each key is requested once, so there's nothing to collapse and the shield misses too.
- Uncacheable responses. Nothing is stored in the edge or the shield, so every request still reaches the origin.
- Traffic from one region. One edge already sends one request upstream, so the shield only adds a hop to every miss.

The shield pays off when many edges ask for the same few keys at the same moment, such as a launch, a purge or a cold start.

## What does the origin see after a cold start or mass purge?

After a cold start or a mass purge, the origin sees close to the full client rate, because every edge cache misses at once. Assume 6,000 client req/s and an origin that answers 2,000 req/s.

```text
before purge, hit ratio 90%:   6,000 x 0.10 =   600 req/s
right after purge, ratio ~0%:  6,000 x 1.00 = 6,000 req/s
origin capacity:                               2,000 req/s
excess:                                        4,000 req/s
minimum ratio to fit:  1 - 2,000 / 6,000 = 66.7%
```

The origin saturates at 2,000 req/s. Its queue grows, requests time out, and retries add load. The ratio climbs only as keys refill, so the origin stays over capacity until the ratio passes about 67%.

Three tools cut that peak, and each has a price:

- Stale serving. [RFC 5861](https://www.rfc-editor.org/rfc/rfc5861) says `stale-while-revalidate` means "caches MAY serve the response in which it appears after it becomes stale, up to the indicated number of seconds." One request refreshes the copy while the rest get the old one. `stale-if-error` does the same during origin errors. The cost is staleness, and [RFC 9111](https://www.rfc-editor.org/rfc/rfc9111) forbids stale responses when a directive such as `must-revalidate` prohibits them.
- Collapsing and a shield tier. They merge simultaneous misses for one key, so the origin sees about one request per key per shield. Waiting requests pay extra latency.
- Warming. Prefetch the hot keys before cutover or right after a purge. The cost is extra origin traffic while the warm-up runs.

Purge by key or tag instead of the whole cache where your CDN supports it. Stagger large purges so each batch of refills stays under the origin's 2,000 req/s.

## Is a higher hit ratio cheaper than a bigger origin?

A higher hit ratio is cheaper than a bigger origin only when the ratio work costs less than the capacity it replaces, so price both at the same load.

| Option | Change to origin load | Cost | Failure mode |
| --- | --- | --- | --- |
| Longer TTLs | Fewer expired misses | Staleness budget | Stale content served |
| Key normalization | Merges duplicate keys | Config and testing | Wrong variant served |
| Tier or shield | Cuts what the origin sees | One more tier to run | Extra hop of latency |
| More edge capacity | Fewer eviction misses | Storage at every edge | No gain on a long tail |
| Bigger origin | Raises the limit, load unchanged | Compute sized for today's ratio | One origin still melts at a purge |

Assume 8,000 client req/s and an origin that answers 1,200 req/s:

```text
minimum ratio = 1 - 1,200 / 8,000 = 85%
at 80%: origin load = 8,000 x 0.20 = 1,600 req/s
```

Each 5-point change moves the origin by 8,000 x 0.05 = 400 req/s. At 80%, the origin needs about 33% more capacity (1,600 / 1,200), or the ratio needs 5 more points.

Price a bigger origin for 1,600 req/s, then price the TTL, key or tier work for 85%. In the sandbox, use the simulator's prices from cogore.com/numbers, which don't match any one cloud provider. Measure the miss types first: more edge capacity does nothing for a long tail of keys that rarely repeat.

[Cogore's About page](https://cogore.com/about) says it this way: "A level checks targets, not one answer. Many designs can pass, and a cheaper or faster design earns more stars." The Cache world on the [level map](https://cogore.com/map) covers this trade-off, and the [sandbox](https://cogore.com/sandbox) gives you an empty board to build on freely.

Each option fits one situation best:

- Longer TTLs: content that can be a few minutes old.
- Key normalization: traffic split by query strings or cookies.
- Tier or shield: many edges missing on the same keys.
- More edge capacity: a skewed workload that evicts hot keys.
- Bigger origin: a long tail that no ratio work will fix.

## Frequently asked questions

### What is a good CDN cache hit ratio?

It depends on the workload and on how fresh content must be. Static assets with long TTLs can reach a high ratio, while personalized HTML and API GETs often can't. Compute the minimum ratio your origin capacity needs first, then set a target per content type.

### What is the difference between request hit ratio and byte hit ratio?

Request hit ratio counts responses served from cache, and byte hit ratio counts the bytes in them. If 900 of 1,000 requests are 10 KB hits and 100 are 10 MB misses, the request ratio is 90%. Only 9 MB of 1,009 MB came from cache, a byte ratio of about 0.9%.

### Does Cache-Control: no-cache stop a CDN from caching a response?

No. The directive allows storage but requires the cache to revalidate with the origin before each reuse, and only no-store forbids storing. A revalidated response can still avoid a full origin transfer.

## What to do next with your system design CDN cache hit ratio

Today, write down your client req/s, your origin capacity and the headroom you want to keep. Compute h >= 1 - capacity / client req/s. That's the system design CDN cache hit ratio your design has to reach.

This week, read how your CDN defines a hit and what it counts. Split its reports by content type and by requests versus bytes, so small hits can't hide large misses.

This month, find the largest miss type (cold, expired, eviction, uncacheable or fragmented keys) and fix it first. Then plan a purge and cold start drill, and decide whether stale serving or warming keeps the origin under capacity.

To work capacity and cost on a live board, [play level 1](https://cogore.com/play/signal-01).

## Sources

[RFC 9111: HTTP Caching](https://www.rfc-editor.org/rfc/rfc9111) · [RFC 5861: HTTP Cache-Control Extensions for Stale Content](https://www.rfc-editor.org/rfc/rfc5861) · [RFC 9110: HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110) · [RFC 8246: HTTP Immutable Responses](https://www.rfc-editor.org/rfc/rfc8246) · [About | Cogore](https://cogore.com/about)

Facts checked on 9 November 2026 against 5 sources.
