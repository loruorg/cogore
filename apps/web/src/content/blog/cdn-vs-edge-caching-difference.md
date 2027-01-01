---
description: What is the CDN vs edge caching difference? A CDN delivers content; edge caching stores reusable responses at its locations. Learn how to size your origin.
faq:
  - answer: Edge caching can improve Core Web Vitals. A cached response shortens time to first byte, which can help Largest Contentful Paint (LCP). A miss still pays the full trip to the origin. The three Core Web Vitals are LCP, INP and CLS.
    question: Does edge caching improve Core Web Vitals?
  - answer: TTFB, or time to first byte, is a diagnostic metric and not a Core Web Vital. The Core Web Vitals are LCP, INP and CLS, so a slow TTFB matters when it delays them. A cached response shortens time to first byte, which can help LCP.
    question: Is TTFB a Core Web Vital?
  - answer: Check the cache status response header to see whether a response came from the edge cache. Cloudflare sends CF-Cache-Status, CloudFront sends X-Cache, and Fastly documents X-Cache. Request the same URL twice and compare the values from the first and second response.
    question: How can I tell if a response came from the edge cache?
image: /blog/cdn-vs-edge-caching-difference/featured-82541e978399.webp
image_alt: Illustration for What is the CDN vs edge caching difference?
publishDate: "2026-12-13"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/cdn-vs-edge-caching-difference#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q72588\",\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q5337692\",\"@type\":\"Thing\",\"description\":\"paradigm of distributed computing\",\"name\":\"Edge computing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Edge_computing\",\"https://www.wikidata.org/wiki/Q5337692\",\"https://www.google.com/search?kgmid=/m/0dc2zs\"]}],\"dateModified\":\"2027-01-01\",\"datePublished\":\"2026-12-13\",\"description\":\"What is the CDN vs edge caching difference? A CDN delivers content; edge caching stores reusable responses at its locations. Learn how to size your origin.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Edge caching can improve Core Web Vitals. A cached response shortens time to first byte, which can help Largest Contentful Paint (LCP). A miss still pays the full trip to the origin. The three Core Web Vitals are LCP, INP and CLS.\"},\"name\":\"Does edge caching improve Core Web Vitals?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"TTFB, or time to first byte, is a diagnostic metric and not a Core Web Vital. The Core Web Vitals are LCP, INP and CLS, so a slow TTFB matters when it delays them. A cached response shortens time to first byte, which can help LCP.\"},\"name\":\"Is TTFB a Core Web Vital?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Check the cache status response header to see whether a response came from the edge cache. Cloudflare sends CF-Cache-Status, CloudFront sends X-Cache, and Fastly documents X-Cache. Request the same URL twice and compare the values from the first and second response.\"},\"name\":\"How can I tell if a response came from the edge cache?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q4778915\",\"@type\":\"Organization\",\"description\":\"American internet infrastructure and website security company\",\"name\":\"Cloudflare\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cloudflare\",\"https://www.wikidata.org/wiki/Q4778915\",\"https://www.google.com/search?kgmid=/g/11csq18n1n\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8811\",\"@type\":\"Thing\",\"description\":\"family of markup languages for displaying content in a web browser\",\"name\":\"HTML\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTML\",\"https://www.wikidata.org/wiki/Q8811\",\"https://www.google.com/search?kgmid=/m/03g20\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q6368\",\"@type\":\"Thing\",\"description\":\"software application for retrieving, presenting, and traversing information resources on the World Wide Web\",\"name\":\"Web browser\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Web_browser\",\"https://www.wikidata.org/wiki/Q6368\",\"https://www.google.com/search?kgmid=/m/082hp\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q7805154\",\"@type\":\"Thing\",\"description\":\"measure of web server responsiveness\",\"name\":\"Time to first byte\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_first_byte\",\"https://www.wikidata.org/wiki/Q7805154\",\"https://www.google.com/search?kgmid=/m/0dlqcw\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q104618838\",\"@type\":\"Thing\",\"description\":\"A set of metrics from Google that measure a webpage's loading performance, interactivity, and visual stability.\",\"name\":\"Core Web Vitals\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q104618838\",\"https://www.google.com/search?kgmid=/g/11llgb83c9\"]}],\"name\":\"What is the CDN vs edge caching difference?\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/ushV-XTyen6hGwfetoCrtJTAf_7-P_w2.webp\"},\"url\":\"https://cogore.com/blog/cdn-vs-edge-caching-difference\"},{\"@id\":\"https://cogore.com/blog/cdn-vs-edge-caching-difference#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q72588\"},{\"@id\":\"https://www.wikidata.org/wiki/Q5337692\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Web Vitals | web.dev\",\"url\":\"https://web.dev/articles/vitals\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9111: HTTP Caching\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9111\"},{\"@type\":\"CreativeWork\",\"name\":\"Default Cache Behavior | Cloudflare Cache docs\",\"url\":\"https://developers.cloudflare.com/cache/concepts/default-cache-behavior/\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 5861: HTTP Cache-Control Extensions for Stale Content\",\"url\":\"https://www.rfc-editor.org/rfc/rfc5861\"},{\"@type\":\"CreativeWork\",\"name\":\"Fastly documentation: cache\",\"url\":\"https://www.fastly.com/documentation/guides/concepts/cache/\"},{\"@type\":\"CreativeWork\",\"name\":\"About | Cogore\",\"url\":\"https://cogore.com/about\"}],\"dateModified\":\"2027-01-01\",\"datePublished\":\"2026-12-13\",\"description\":\"What is the CDN vs edge caching difference? A CDN delivers content; edge caching stores reusable responses at its locations. Learn how to size your origin.\",\"headline\":\"What is the CDN vs edge caching difference?\",\"image\":\"https://api.birchseek.com/m/ushV-XTyen6hGwfetoCrtJTAf_7-P_w2.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/cdn-vs-edge-caching-difference#webpage\"},\"keywords\":[\"cdn vs edge caching difference\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/cdn-vs-edge-caching-difference#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"},{\"@id\":\"https://www.wikidata.org/wiki/Q4778915\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8811\"},{\"@id\":\"https://www.wikidata.org/wiki/Q6368\"},{\"@id\":\"https://www.wikidata.org/wiki/Q7805154\"},{\"@id\":\"https://www.wikidata.org/wiki/Q104618838\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1485},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"email\":\"contact@cogore.com\",\"image\":{\"@id\":\"https://cogore.com/#logo\"},\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]}],\"legalName\":\"Internet Technology Services LLC\",\"logo\":{\"@id\":\"https://cogore.com/#logo\",\"@type\":\"ImageObject\",\"contentUrl\":\"https://cogore.com/icons/chip-512.png\",\"url\":\"https://cogore.com/icons/chip-512.png\"},\"name\":\"Cogore\",\"sameAs\":[\"https://github.com/zhom/cogore\"],\"url\":\"https://cogore.com/\"}]}"
tags:
  - cdn
  - edge caching
  - cache hit ratio
  - origin load
  - cache-control
  - system design
title: What is the CDN vs edge caching difference?
updatedDate: "2027-01-01"
---

**The CDN vs edge caching difference is network against action: a CDN is the distributed network that delivers your content, and edge caching is the act of keeping reusable responses at that network's locations. They are two layers of one design, so you don't pick between them. A cache hit ends at the edge, while a miss still travels to the origin.**

The gap between the two shows up when the [cache](https://cogore.com/learn/caching) is empty. If a purge clears it while 2,000 req/s arrive, all of them reach an origin that might answer 300. The CDN stays online and has nothing to serve.

After reading, you'll know how to size the origin behind an edge cache and whether a CDN alone is enough.

> **Key Takeaways**
> - Miss traffic = req/s x (1 - hit ratio). At 2,000 req/s and a hypothetical 90% hit ratio, 200 req/s reach the origin.
> - Responses marked private or no-store must never sit in a shared cache ([RFC 9111](https://www.rfc-editor.org/rfc/rfc9111)).
> - When two designs meet the p99 target, the cheaper one wins.

## What is the CDN vs edge caching difference?

The CDN vs edge caching difference comes down to two jobs. A CDN decides where copies can live, and edge caching decides what's stored there and for how long.

| Term | What it is | What it decides |
| --- | --- | --- |
| CDN | Network of locations that delivers content | Where copies can live |
| Edge caching | Shared cache in those locations | What is stored, and for how long |
| Edge server | One machine at one location | Capacity and failure at that point |
| Edge computing | Code running at the edge | Per-request logic, not caching |

The line runs between function and system. Edge caching is the function: it keeps reusable content on servers near users.

[RFC 9111](https://www.rfc-editor.org/rfc/rfc9111) calls this kind of store a shared cache: "A shared cache is a cache that stores responses for reuse by more than one user".

That gap matters. Responses with per-user data need explicit rules before an edge cache may keep them, and you write those rules with headers such as Cache-Control.

If edge caching is off, or the rules match nothing, the CDN is a pass-through. Every request reaches the origin. Nothing is saved.

An edge server is narrower than either term. It is one machine that answers requests near users or devices.

Edge computing is a separate idea. It runs your code on the same kind of servers, close to where the requests and data start.

Edge code by itself doesn't cut origin load. A function that calls the origin on every request sends the same traffic back. Without a cache rule, the origin gets no relief.

- Use a CDN to reach users in many regions through one delivery path.
- Use edge caching to cut origin load when the same responses repeat.
- Reason about one edge server when you need one location's capacity or failure.
- Use edge computing for per-request logic such as redirects or access checks.

## What can the edge store, and for how long?

An edge cache stores a response only when the origin's headers and the cache key allow it, and it reuses that copy only while the copy is fresh.

Two cases cover most responses:

- **Static assets.** Every user gets the same bytes, so the URL alone works as the key.
- **HTML and API responses.** They can be stored under two rules: nothing in the body may be personal, and the key must include everything that changes the body, such as path, query string or language.

Content type alone doesn't make a response cacheable on Cloudflare. [Cloudflare's docs](https://developers.cloudflare.com/cache/concepts/default-cache-behavior/) state that "Cloudflare only caches based on file extension and not by MIME type."

[RFC 9111](https://www.rfc-editor.org/rfc/rfc9111) sets the rule for per-user responses. For an account page sent with `Cache-Control: private`, "a shared cache MUST NOT store the response (i.e., the response is intended for a single user)."

A product image sent with `public, s-maxage` is the opposite case. The RFC says `s-maxage` means "for a shared cache, the maximum age specified by this directive overrides the maximum age specified by either the max-age directive or the Expires header field." The edge may keep the image, and the browser follows its own `max-age`.

Freshness is where it breaks. When the TTL ends, the cache can't reuse the copy as is. It has two choices: revalidate with the origin, or refetch the whole response.

[RFC 5861](https://www.rfc-editor.org/rfc/rfc5861) softens that edge. It says `stale-while-revalidate` means "caches MAY serve the response in which it appears after it becomes stale, up to the indicated number of seconds." For `stale-if-error`, it allows that "a cached stale response MAY be used to satisfy the request, regardless of other freshness information."

The TTL is a trade.

| TTL | Refetches per location | A bad deploy stays visible |
| --- | --- | --- |
| Short | Often, for a hot object | Only briefly |
| Long | Rarely | Until the TTL ends, unless you purge |

A hot key adds a third failure, a stampede:

- Load: 2,000 req/s on one object.
- Refill time: 500 ms.
- Misses before the new copy lands: 2,000 req/s x 500 ms = about 1,000 requests.
- Result: an origin that answers 300 req/s saturates.

## How many requests reach the origin behind an edge cache?

Here's where the CDN vs edge caching difference costs you. Behind an edge cache, the share of requests that reach the origin equals the miss share: miss traffic = req/s x (1 - hit ratio).

Assume 2,000 req/s arrive and the origin answers 500 req/s.

```text
miss traffic = req/s x (1 - hit ratio)

hit 95%: 2,000 req/s x 0.05 =   100 req/s  (20% of 500 req/s)
hit 80%: 2,000 req/s x 0.20 =   400 req/s  (80% of 500 req/s)
hit 70%: 2,000 req/s x 0.30 =   600 req/s  (120%, over capacity)
hit  0%: 2,000 req/s x 1.00 = 2,000 req/s  (400%)
```

At 70%, 600 req/s arrive at a part that answers 500. The queue grows, and p99 climbs until requests time out.

An edge cache doesn't bypass the origin for misses. Every miss goes there. A cold cache or a purge pushes the hit ratio toward 0, so up to 2,000 req/s land on the origin at once.

A request can pass four places on its way in:

1. The browser cache.
2. The CDN edge.
3. An origin shield, a shared cache tier that merges misses from many edge locations.
4. An application or [object cache in front of the database](https://cogore.com/blog/read-replicas-vs-caching).

Each step is farther from the user than the last. The latency ladder at cogore.com/numbers gives the distance for each step. Every hit ends the trip early.

How the application cache gets filled is its own choice, covered in [cache-aside vs write-through](https://cogore.com/vs/cache-aside-vs-write-through).

Weigh the layers as a cost and p99 trade-off:

- A CDN alone is enough while miss traffic stays under 500 req/s and the p99 target passes.
- Add a shield or an application cache only when purges or cold starts push miss traffic over capacity.
- Each added layer costs money and adds one more thing to invalidate.

To test the path, build it on the [sandbox board](https://cogore.com/sandbox), then try the Cache world levels.

## Frequently asked questions

### Do I need both a CDN and edge caching?

Usually, yes. They're two layers of one design: the CDN supplies the locations, and edge caching decides what those locations keep.

### Does edge caching improve Core Web Vitals?

Edge caching can help Core Web Vitals through a faster first byte. A cached response shortens time to first byte, which can help Largest Contentful Paint (LCP), while a miss still pays the full trip to the origin. [The three Core Web Vitals](https://web.dev/articles/vitals) are LCP, INP and CLS.

So a slow first byte matters most when it delays LCP.

### How can I tell if a response came from the edge cache?

Read the cache status response header.

[Fastly documents X-Cache](https://www.fastly.com/documentation/guides/concepts/cache/) as well. Request the same URL twice and compare the values.

## Where can you try this on a Cogore board?

A Cogore board lets you watch the miss path fail before you size a real origin. Build a cache in front of an origin, run it under load, purge the cache, and see which part glows hot.

[Cogore runs in the browser](https://cogore.com/about), and its simulation is deterministic: the same design always gets the same result. Change one layer, rerun, and keep a layer only when the p99 target needs it at the lowest cost.

[Play level 1](https://cogore.com/play/signal-01). To jump to the Cache world instead, use the [level map](https://cogore.com/map).

## Sources

[RFC 9111: HTTP Caching](https://www.rfc-editor.org/rfc/rfc9111) · [Default Cache Behavior | Cloudflare Cache docs](https://developers.cloudflare.com/cache/concepts/default-cache-behavior/) · [RFC 5861: HTTP Cache-Control Extensions for Stale Content](https://www.rfc-editor.org/rfc/rfc5861) · [Web Vitals | web.dev](https://web.dev/articles/vitals) · [Fastly documentation: cache](https://www.fastly.com/documentation/guides/concepts/cache/) · [About | Cogore](https://cogore.com/about)

Facts checked on 10 December 2026 against 6 sources.
