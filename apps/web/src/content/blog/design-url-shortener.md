---
description: How to design a URL shortener? Set targets, use the code as primary key, size the cache from the hit rate, redirect with 302. Learn what saturates first.
faq:
  - answer: Set targets for p99 latency, error rate and monthly cost, then estimate redirects per second and storage. Store each code as a primary key, generate unique codes, and size a cache from the hit rate that keeps database reads within capacity. Redirect with 301 or 302, and send analytics as an asynchronous event off the redirect path.
    question: What is the simplest way to design a URL shortener?
  - answer: Pick the shortest length where 62^n exceeds the total links created over the retention period. Six base62 characters give 62^6 = 56,800,235,584 codes, and seven give 62^7 = 3,521,614,606,208. At 100 new links/s kept for 5 years, you create 15,768,000,000 links, so six characters fit.
    question: How long should a short code be?
  - answer: "A SQL database or a key-value store can both serve a URL shortener, because the access pattern is one lookup by key: code in, destination out. Check the database documentation for how it handles primary-key reads, compare the USD/mo of each node on cogore.com/numbers, and confirm the cache hit rate your targets require."
    question: Should a URL shortener use SQL or a key-value store?
publishDate: "2026-12-22"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/design-url-shortener#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q42253\",\"@type\":\"Thing\",\"description\":\"web address to a particular file or page\",\"name\":\"URL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/URL\",\"https://www.wikidata.org/wiki/Q42253\",\"https://www.google.com/search?kgmid=/m/07xy0\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]}],\"datePublished\":\"2026-12-22\",\"description\":\"How to design a URL shortener? Set targets, use the code as primary key, size the cache from the hit rate, redirect with 302. Learn what saturates first.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Set targets for p99 latency, error rate and monthly cost, then estimate redirects per second and storage. Store each code as a primary key, generate unique codes, and size a cache from the hit rate that keeps database reads within capacity. Redirect with 301 or 302, and send analytics as an asynchronous event off the redirect path.\"},\"name\":\"What is the simplest way to design a URL shortener?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Pick the shortest length where 62^n exceeds the total links created over the retention period. Six base62 characters give 62^6 = 56,800,235,584 codes, and seven give 62^7 = 3,521,614,606,208. At 100 new links/s kept for 5 years, you create 15,768,000,000 links, so six characters fit.\"},\"name\":\"How long should a short code be?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A SQL database or a key-value store can both serve a URL shortener, because the access pattern is one lookup by key: code in, destination out. Check the database documentation for how it handles primary-key reads, compare the USD/mo of each node on cogore.com/numbers, and confirm the cache hit rate your targets require.\"},\"name\":\"Should a URL shortener use SQL or a key-value store?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q165194\",\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8777\",\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q183427\",\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q6368\",\"@type\":\"Thing\",\"description\":\"software application for retrieving, presenting, and traversing information resources on the World Wide Web\",\"name\":\"Web browser\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Web_browser\",\"https://www.wikidata.org/wiki/Q6368\",\"https://www.google.com/search?kgmid=/m/082hp\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q15718485\",\"@type\":\"Thing\",\"description\":\"name of American social networking service between 2006–2023\",\"name\":\"Twitter\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Twitter\",\"https://www.wikidata.org/wiki/Q15718485\"]}],\"name\":\"How to design a URL shortener from four targets\",\"url\":\"https://cogore.com/blog/design-url-shortener\"},{\"@id\":\"https://cogore.com/blog/design-url-shortener#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q42253\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Index Types\",\"url\":\"https://www.postgresql.org/docs/current/indexes-types.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Best practices for designing and using partition keys effectively in DynamoDB\",\"url\":\"https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/bp-partition-key-design.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Announcing Snowflake\",\"url\":\"https://blog.twitter.com/engineering/en_us/a/2010/announcing-snowflake\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9110: HTTP Semantics\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9110.html\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9111: HTTP Caching\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9111.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Safe Browsing APIs (v4) | Google for Developers\",\"url\":\"https://developers.google.com/safe-browsing/v4\"},{\"@type\":\"CreativeWork\",\"name\":\"About Cogore\",\"url\":\"https://cogore.com/about\"}],\"dateModified\":\"2026-12-22\",\"datePublished\":\"2026-12-22\",\"description\":\"How to design a URL shortener? Set targets, use the code as primary key, size the cache from the hit rate, redirect with 302. Learn what saturates first.\",\"headline\":\"How to design a URL shortener from four targets\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/design-url-shortener#webpage\"},\"keywords\":[\"how to design a url shortener\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/design-url-shortener#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q165194\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8777\"},{\"@id\":\"https://www.wikidata.org/wiki/Q183427\"},{\"@id\":\"https://www.wikidata.org/wiki/Q6368\"},{\"@id\":\"https://www.wikidata.org/wiki/Q15718485\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2853},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"rate-seeking algorithm\",\"name\":\"Exponential backoff\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Exponential_backoff\",\"https://www.wikidata.org/wiki/Q1417920\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - system design
  - url shortener
  - caching
  - capacity planning
  - http redirects
  - rate limiting
title: How to design a URL shortener from four targets
---

**How to design a url shortener: set targets first (p99 latency, error rate, monthly cost), store each code as the primary key, and size a cache from the hit rate that keeps the database within capacity. Generate codes with a base62 counter, whose failure mode is a write bottleneck, and redirect with 302 so every click reaches your servers. Send click analytics asynchronously, off the redirect path.**

A design review or an interview asks how to design a URL shortener, and the usual answer is a row of boxes: load balancer, app server, database, cache. None of the boxes has a number.

Working through the arithmetic, you can size each part, name the part that saturates and at what rate, and defend the code scheme, the redirect status and the cache policy with a primary source.

> **Key Takeaways**
> - A cache is needed when redirect req/s exceeds database capacity, and the required hit rate is h = 1 - (database capacity / redirect req/s).
> - Each code scheme fails differently: hashed codes collide and force retries, a single counter bottlenecks writes, and sequential codes are guessable.
> - After a cache restart, the full redirect rate reaches the database, so size it for that moment or shed traffic.

## How do you design a URL shortener against targets?

A URL shortener design starts from four numbers you can check (redirect rate, p99 latency, error rate and monthly cost), and traffic and storage follow from them by arithmetic.

1. Write the targets. Assume 5,000 redirects/s, p99 under 200 ms, an error rate under 0.1% and a cap of 60 USD/mo. Take latency and throughput figures from the ladder published at [cogore.com/numbers](https://cogore.com/numbers).

2. Set the read:write ratio and creation rate. Assume 100 redirects for every link created, so creation is 5,000 / 100 = 50 links/s. Reads and writes now have separate rates, and each gets its own part later.

3. Multiply storage out. Assume records live for 2 years and take 300 B each, including index overhead.

```text
creates/s       = 5,000 / 100                 = 50
records/day     = 50 x 86,400                 = 4,320,000
retention       = 2 years x 365 days          = 730 days
records total   = 4,320,000 x 730             = 3,153,600,000
storage         = 3,153,600,000 x 300 B       = 946,080,000,000 B
                                              = about 946 GB
```

A common mistake is stopping at records per day. Retention multiplies the total by 730. The same method applies to other systems in [how to estimate storage for a system design](https://cogore.com/blog/estimate-storage-system-design).

4. Define the data model. Use one table with five fields: `short_code` as the primary key, `long_url`, `created_at`, `expires_at` and `owner_id`. Every redirect asks one question, "which URL belongs to this code?", so the code must be the key.

[The PostgreSQL documentation](https://www.postgresql.org/docs/current/indexes-types.html) says "B-trees can handle equality and range queries on data that can be sorted into some ordering." A primary-key lookup is an equality query on a B-tree. Indexing by `long_url` instead is a mistake, because no redirect ever searches by it.

The result is one table and about 946 GB of storage to price against the 60 USD/mo cap. Any design that meets every target passes. The cheaper one wins.

## What saturates first, and how big must the cache be?

The first question in how to design a URL shortener is what breaks. With one database node and no cache, the database saturates first, and the cache has to hold the codes that draw the share of reads the database can't answer.

```text
Assumptions: 5,000 redirects/s, one database node answers 1,000 req/s,
500 B per cache entry, 2,000,000 codes draw the reads the cache must absorb.

No cache:   5,000 req/s reach the database. It can answer 1,000.
With cache: database load = 5,000 x (1 - h)
Required:   h = 1 - (1,000 / 5,000) = 0.8
Memory:     2,000,000 codes x 500 B = 1,000,000,000 B, about 1 GB
```

At h = 0.8 the database runs at exactly its limit, so aim higher. At h = 0.9 it sees 500 req/s.

Measure the hot set from your access log: it's the smallest group of codes whose reads add up to the required h.

Cap the cache's memory and evict the least frequently used codes when it fills.

Every short-code entry is about the same size and reads are skewed, so a burst of one-off codes can't push out a code read all day.

One viral code sends every read to the one cache node that owns its key. Copy that entry to several nodes or keep a small cache inside each app server. The database side has the same risk: [the DynamoDB documentation](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/bp-partition-key-design.html) tells you to "Design your application for uniform activity across all logical partition keys in the Table and its secondary indexes."

You can rebuild this break-and-fix on the [level map](https://cogore.com/map): run the no-cache board, read the saturated part, then add the cache.

Assume 25 USD/mo per database node or replica and 20 USD/mo per cache node, and swap in the part prices from [Cogore's numbers page](https://cogore.com/numbers). Cogore parts and prices don't match one cloud provider exactly.

| Design (cheaper first) | Part that limits flow | Cost |
|---|---|---|
| Cache only | Database sees 5,000 x (1 - h); needs h of 0.8 | 25 + 20 = 45 USD/mo |
| Cache plus read replica | Two nodes answer 2,000 req/s; needs h of 0.6 | 25 + 25 + 20 = 70 USD/mo |
| Partitioned store | 5,000 / 1,000 = 5 nodes; a hot key loads one | 5 x 25 = 125 USD/mo |

Against the 60 USD/mo cap, only the cache-only design passes. It's the cheapest answer to how to design a URL shortener that meets every target.

## How should short codes be generated?

When you work out how to design a URL shortener, judge each code scheme by how it fails: a hash collides, a counter bottlenecks writes and leaks order, a key service adds a part to run, and a time-based ID is too long.

| Scheme | How it makes a code | Failure mode | When it wins |
| --- | --- | --- | --- |
| Truncated hash plus collision check | Hash the long URL, keep the first characters | A collision forces a retry and an extra database read per create | Same URL should give the same code |
| Single counter plus base62 | Increment one number, encode it | The counter is a write bottleneck, and codes are guessable in sequence | Low create rate, one database |
| Key generation service | Hand out pre-made code ranges to app servers | A new part to keep alive | High create rate, short codes |
| Time-based 64-bit ID | Timestamp, worker number, sequence | Encoded code is 11 characters | Many writers, no coordination |

A hash needs a uniqueness check on every create. When two URLs map to one code, the service salts the input and tries again, and each retry reads the database once more.

A single counter sends every create through one writer. Because codes come out in order, anyone can enumerate links by counting upward.

Shuffling the bits or adding a random offset hides the order, but it is a separate step with its own cost: the mapping must stay stable and secret.

A key generation service hands each app server a range, so the counter is touched once per range instead of once per create. If the service goes down, creates stop when the ranges run out.

The code space is rarely the limit. With 7 base62 characters and an assumed 100 creates/s kept for 5 years:

```text
62^7            = 3,521,614,606,208 codes
100/s x 31,536,000 s/yr x 5 yr = 15,768,000,000 codes
3,521,614,606,208 / 15,768,000,000 = about 223x headroom
```

[Twitter's engineering post that introduced Snowflake](https://blog.twitter.com/engineering/en_us/a/2010/announcing-snowflake) says its 64-bit IDs are built from a "timestamp, worker number and sequence number", so each worker mints IDs without asking a central counter.

The cost is length. 62^10 is about 8.4 x 10^17 and 2^64 is about 1.8 x 10^19, so a 64-bit value needs up to 11 base62 characters, longer than a short link should be.

Custom aliases collide with generated codes. Reserve a namespace: generated codes are always exactly 7 characters, and aliases must be 8 or more characters or contain a hyphen. The primary key still rejects a duplicate that slips through.

Pick a hash to deduplicate repeat submissions of one URL, and a counter for a small service on a single database. A key generation service suits high create rates where codes must stay short. A time-based ID suits internal links where length doesn't matter and workers can't coordinate.

## Should a short link redirect with 301, 302, 307 or 308?

A short link service should answer a GET with 302, because RFC 9110 lets caches keep a 301, and a kept 301 hides later clicks from your server.

[RFC 9110 (HTTP Semantics)](https://www.rfc-editor.org/rfc/rfc9110.html) defines the codes. Section 15.4.2 says a 301 means the target resource "has been assigned a new permanent URI and any future references to this resource ought to use one of the enclosed URIs."

Section 15.4.3 says a 302 means the resource sits at another URI temporarily, so "the client ought to continue to use the target URI for future requests."

Sections 15.4.8 and 15.4.9 add 307 and 308. Section 15.4.8 says that on a 307 the user agent "MUST NOT change the request method" when it follows the redirect, and 308 is the permanent twin.

A short link is opened with GET, so 307 behaves like 302 and 308 like 301 here. The method rule only matters for a POST.

Caching separates the two groups. RFC 9110 section 15.1 lists 301 among the status codes a cache can reuse with heuristic expiration, and 302 isn't on that list.

[RFC 9111 (HTTP Caching)](https://www.rfc-editor.org/rfc/rfc9111.html) section 4.2.2 says a cache "MAY assign a heuristic expiration time when an explicit time is not specified." Section 5.2.2.1 defines `max-age`, which marks a response stale once its age passes the stated number of seconds.

| Code | Later clicks | Server load | Click counts |
|---|---|---|---|
| 301 or 308 | May be answered by a browser or cache | Lower | Undercounted |
| 302 or 307 | Reach the server | Higher | Complete |

This design uses 302 with no `max-age`. All 5,000 redirects/s reach the app tier, which the earlier sizing already counts. The [cache](https://cogore.com/learn/caching) in front of the database absorbs the lookups.

 

### Keep click counting off the redirect path

The handler looks up the code, writes one event to a queue and returns the 302. It never waits for the consumer that counts clicks. Assume the consumer takes 300 ms per event.

```text
Handler waits for the consumer (300 ms per event):
  every redirect takes at least 300 ms, over the 200 ms p99 target
Handler writes the event and returns:
  redirect latency stays flat, whatever the consumer does
```

With the waiting handler, redirect p99 rises with consumer delay. When the consumer falls behind and the queue fills, [backpressure](https://cogore.com/learn/backpressure) would push that delay back onto redirects.

Use [load shedding](https://cogore.com/learn/load-shedding) instead: drop or sample events once the queue is full. Counts run a little low during the spike, and redirects stay fast.

## What happens to a URL shortener design when the cache restarts?

When the cache restarts, a URL shortener sends every redirect to the database, and the database can answer only a fifth of them. Assume 5,000 redirects/s, one database node that answers 1,000 req/s, a p99 target under 200 ms and an error rate under 0.1%.

### Cache loss, minute by minute

```text
02:47  The cache node restarts. Hit rate falls from the 80% the design needs to 0%.
02:48  5,000 req/s reach the database. It answers 1,000.
02:48  4,000 req/s wait in a queue or time out.
02:49  p99 is far past 200 ms. Errors are far past 0.1%.
02:50  The cache refills at most 1,000 entries/s, the rate the database can answer.
```

The refill is slow because it depends on the part that's already saturated. That's the moment most answers to how to design a URL shortener skip. Warm the cache before the node takes traffic, and shed load or serve stale entries while it refills.

A [read replica](https://cogore.com/learn) can take cold reads. If shedding isn't allowed, size the database for the cold-start rate: 5,000 req/s needs five nodes' worth of capacity, and the monthly cost cap may not allow that.

### Database loss

With a warm cache, redirects for hot codes keep working, because those answers never touch the database. Reads of cold codes fail, since the cache has no copy and the database can't answer. Creation fails completely, because every new code needs a write.

### A retry storm on creation

Clients that retry on a timeout multiply the write rate. Suppose 400 creates/s time out and each client retries 3 times at once. That adds 1,200 writes/s, so 1,600 writes/s reach a database that answers 1,000.

Idempotent creation returns the same code when the same long URL and key arrive again, so a retry doesn't create a second row. Capped retries with backoff spread the remaining attempts over time instead of sending them in one burst.

## How do you handle expired links and abusive creation?

Part of how to design a URL shortener is the end of a link's life. An expired, deleted or disabled short link returns 410 Gone, and abuse on creation is held back by a rate limit and a check of the destination.

For expiry, store an expiry time in each row and compare it with the clock on every read. [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) says the 410 status code "indicates that access to the target resource is no longer available at the origin server and that this condition is likely to be permanent."

A 404 only says the server "did not find a current representation for the target resource", so it can't tell a client that the link was removed on purpose.

Give each cache entry a TTL no longer than the time left before expiry. If the TTL runs past it, a stale entry serves the expired link until the TTL ends. A deleted or disabled link has the same problem, so delete its cache key when you change the row.

To limit creation, put a [token bucket](https://cogore.com/learn/token-bucket) in front of the create endpoint, one per user or IP. The bucket allows a burst and then a steady refill rate.

If the bucket holds 10 tokens and refills 1 token per second, a client can create 10 links at once and then 1 link per second. A comparison of [five rate limiting algorithms](https://cogore.com/blog/system-design-rate-limiting-algorithm) covers the alternatives.

Check the long URL before you store it. [Google's Safe Browsing documentation](https://developers.google.com/safe-browsing/v4) says the API lets applications "check URLs against Google's constantly updated lists of unsafe web resources."

A published list has false negatives: a harmful URL that isn't listed yet passes. Re-check stored links on a schedule, and keep a way to turn a link off.

A disabled link returns 410, the same as a removed one, and the row stays so the code can't be reissued. The link's owner can disable it, and so can an operator who handles abuse reports or a failed re-check.

## Frequently asked questions

### What is the simplest way to design a URL shortener?

Set targets for p99 latency, error rate and monthly cost, then estimate redirects per second and storage. Store each code as a primary key, generate unique codes, and size a cache from the hit rate that keeps database reads within capacity. Redirect with 302, and send analytics as an asynchronous event off the redirect path.

### How long should a short code be?

Pick the shortest length where 62^n exceeds the total links created over the retention period. Six base62 characters give 62^6 = 56,800,235,584 codes, and seven give 62^7 = 3,521,614,606,208. At 100 new links/s kept for 5 years, you create 15,768,000,000 links, so six characters fit.

### Should a URL shortener use SQL or a key-value store?

Either can serve it, because the access pattern is one lookup by key: code in, destination out. Compare the USD/mo of each node on cogore.com/numbers, and confirm the cache hit rate your targets require.

## Replay the broken board and fix it yourself

To practice how to design a url shortener, take the break-then-fix pattern to a board you can run. The [URL shortener challenge](https://cogore.com/c/url-shortener) puts this system on a board: build the simple design, run it, and read which part glows hot. Change one part and run it again.

[The Cogore simulator is deterministic](https://cogore.com/about), so replaying the same design gives the same result every time. You can compare two fixes by the numbers each run produces.

[Play level 1 in the Signal world](https://cogore.com/play/signal-01), where you place your first server and work with capacity and cost.

## Sources

[PostgreSQL Documentation: Index Types](https://www.postgresql.org/docs/current/indexes-types.html) · [Best practices for designing and using partition keys…](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/bp-partition-key-design.html) · [Announcing Snowflake](https://blog.twitter.com/engineering/en_us/a/2010/announcing-snowflake) · [RFC 9110: HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110.html) · [RFC 9111: HTTP Caching](https://www.rfc-editor.org/rfc/rfc9111.html) · [Safe Browsing APIs (v4) | Google for Developers](https://developers.google.com/safe-browsing/v4) · [About Cogore](https://cogore.com/about)

Facts checked on 19 December 2026 against 7 sources.
