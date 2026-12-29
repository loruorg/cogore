---
description: "Get back of the envelope estimation examples: divide daily requests by 86,400 s for req/s, apply a 3x peak, then check storage, cache and servers. Start now."
faq:
  - answer: QPS and req/s both count requests per second, so the two units measure the same rate. QPS usually means queries sent to a database or search service, while req/s counts requests to any part. Pick one unit for the whole estimate and state what it counts.
    question: Is QPS the same as req/s?
  - answer: An estimate does not replace a load test, because they do different jobs. An estimate picks a design and a target before anything exists, and a load test measures the built system against that target. Run the test once you have code, then compare its numbers with your estimate.
    question: Does an estimate replace a load test?
  - answer: "An estimate should carry one or two significant digits, because your inputs are round assumptions and extra digits claim precision they don't have. For example, write 2,000 req/s instead of 1,987 req/s, since the second figure claims more precision than the inputs support."
    question: How many significant digits should an estimate carry?
  - answer: "Run the estimate at two ratios, one read-heavy and one write-heavy, and compare the results. If the same design passes at both ratios, the unknown ratio doesn't matter for that design. If the design fails at one of them, measure that ratio first."
    question: "What do I do when I don't know the read-to-write ratio?"
image: /blog/back-envelope-estimation-examples/featured-43affabf7836.webp
image_alt: Illustration for Solve back of the envelope estimation examples
publishDate: "2026-12-04"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/back-envelope-estimation-examples#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q4839010\",\"@type\":\"Thing\",\"description\":\"rough calculation used to find the order of value of a variable rather then the exact value\",\"name\":\"Back-of-the-envelope calculation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Back-of-the-envelope_calculation\",\"https://www.wikidata.org/wiki/Q4839010\",\"https://www.google.com/search?kgmid=/g/11b635jqj_\"]}],\"datePublished\":\"2026-12-04\",\"description\":\"Get back of the envelope estimation examples: divide daily requests by 86,400 s for req/s, apply a 3x peak, then check storage, cache and servers. Start now.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"QPS and req/s both count requests per second, so the two units measure the same rate. QPS usually means queries sent to a database or search service, while req/s counts requests to any part. Pick one unit for the whole estimate and state what it counts.\"},\"name\":\"Is QPS the same as req/s?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"An estimate does not replace a load test, because they do different jobs. An estimate picks a design and a target before anything exists, and a load test measures the built system against that target. Run the test once you have code, then compare its numbers with your estimate.\"},\"name\":\"Does an estimate replace a load test?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"An estimate should carry one or two significant digits, because your inputs are round assumptions and extra digits claim precision they don't have. For example, write 2,000 req/s instead of 1,987 req/s, since the second figure claims more precision than the inputs support.\"},\"name\":\"How many significant digits should an estimate carry?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Run the estimate at two ratios, one read-heavy and one write-heavy, and compare the results. If the same design passes at both ratios, the unknown ratio doesn't matter for that design. If the design fails at one of them, measure that ratio first.\"},\"name\":\"What do I do when I don't know the read-to-write ratio?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q518730\",\"@type\":\"Thing\",\"description\":\"scale of numbers with a fixed ratio\",\"name\":\"Order of magnitude\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Order_of_magnitude\",\"https://www.wikidata.org/wiki/Q518730\",\"https://www.google.com/search?kgmid=/g/1hb_fxq7z\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q3414243\",\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]}],\"name\":\"Solve back of the envelope estimation examples\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/7NK23uhu3RNj8zBjDg2xCf3tZ-pthxJw.webp\"},\"url\":\"https://cogore.com/blog/back-envelope-estimation-examples\"},{\"@id\":\"https://cogore.com/blog/back-envelope-estimation-examples#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q4839010\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"NIST Reference on Constants, Units, and Uncertainty: Prefixes for binary multiples\",\"url\":\"https://physics.nist.gov/cuu/Units/binary.html\"},{\"@type\":\"CreativeWork\",\"name\":\"About Cogore\",\"url\":\"https://cogore.com/about\"},{\"@type\":\"CreativeWork\",\"name\":\"LRU vs LFU\",\"url\":\"https://cogore.com/vs/lru-vs-lfu\"}],\"dateModified\":\"2026-12-04\",\"datePublished\":\"2026-12-04\",\"description\":\"Get back of the envelope estimation examples: divide daily requests by 86,400 s for req/s, apply a 3x peak, then check storage, cache and servers. Start now.\",\"headline\":\"Solve back of the envelope estimation examples\",\"image\":\"https://api.birchseek.com/m/7NK23uhu3RNj8zBjDg2xCf3tZ-pthxJw.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/back-envelope-estimation-examples#webpage\"},\"keywords\":[\"back of the envelope estimation examples\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/back-envelope-estimation-examples#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q518730\"},{\"@id\":\"https://www.wikidata.org/wiki/Q3414243\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":3040},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"rate-seeking algorithm\",\"name\":\"Exponential backoff\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Exponential_backoff\",\"https://www.wikidata.org/wiki/Q1417920\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"clock deviation from perfect periodicity\",\"name\":\"Jitter\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Jitter\",\"https://www.wikidata.org/wiki/Q1052698\",\"https://www.google.com/search?kgmid=/m/0bb8g\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"JavaScript runtime environment\",\"name\":\"Node.js\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Node.js\",\"https://www.wikidata.org/wiki/Q756100\",\"https://www.google.com/search?kgmid=/m/0bbxf89\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - system design
  - capacity estimation
  - caching
  - latency
  - cost estimation
title: Solve back of the envelope estimation examples
---

**Back of the envelope estimation examples follow one chain: daily requests divided by 86,400 s/day give average req/s, a stated peak factor gives peak req/s, then storage (GB), cache memory (GB) and server count each meet one part's limit.** Checking each result against one part's limit turns a number into a design decision.

In a design review, someone asks "will this hold?" and nobody has a number. A system design interview asks the same question against a clock.

At 10 million requests/day, the average is about 116 req/s (10,000,000 ÷ 86,400 s). If that assumption is off by 3x, server count is off by 3x too. Each worked example shows every line of arithmetic and ends with a pass or fail check on the design.

> **Key Takeaways**
> - Storage and bandwidth scale linearly with each assumption, while database load follows the miss ratio and swings hardest.
> - A design passes when every part stays under its limit, and of the designs that pass, the cheaper one wins.
> - Cost in USD/mo and the pass or fail check come after the number.
> - Label each figure with its source or mark it as an assumption.

## Which unit conversions and peak factors do back of the envelope estimation examples need?

Five reference values cover most estimates: seconds per day, seconds per year, decimal byte units, binary byte units and one stated peak factor.

| Quantity | Value | Rounding used in estimates |
|---|---|---|
| Seconds per day | 24 x 60 x 60 = 86,400 s | About 100,000 s for mental math |
| Seconds per year | 86,400 x 365 = 31,536,000 s | About 30,000,000 s |
| KB, MB, GB, TB (powers of 1,000) | 1,000 B; 1,000,000 B; 10^9 B; 10^12 B | Used as written |
| KiB, MiB, GiB (powers of 1,024) | 1,024 B; 1,048,576 B; 1,073,741,824 B | Only to convert a spec quoted in binary units |
| Average-to-peak factor | 3x | Assumption, explained below |

Dividing by 100,000 instead of 86,400 understates req/s by about 14%. That's small next to the uncertainty in the daily request count, which back of the envelope estimation examples can't pin down anyway.

### Decimal or binary units

[The NIST page on prefixes for binary multiples](https://physics.nist.gov/cuu/Units/binary.html) states that "In December 1998 the International Electrotechnical Commission (IEC), the leading international organization for worldwide standardization in electrotechnology, approved as an IEC International Standard names and symbols for prefixes for binary multiples for use in the fields of data processing and data transmission." Those names are kibi, mebi and gibi, so 1 KiB is 1,024 bytes.

Use decimal units in estimates: 1 KB = 1,000 bytes. The gap between KB and KiB is 2.4% (1,024 / 1,000 = 1.024).

The gap grows to about 7% at the GB scale and about 10% at TB. The order of magnitude doesn't change.

### Why the peak factor is 3x

The 3x factor assumes the busiest hour holds about 12% of a day's traffic. A flat day would put 1/24, or about 4.2%, in every hour. So the busiest hour runs at 0.12 x 24 = 2.9 times the average, which rounds to 3x.

The factor depends on the product. If the busiest hour held 20% of daily traffic, the same arithmetic gives 0.20 x 24 = 4.8x. Start at 3x, and change it once you've measured your traffic shape.

Cogore's [concept pages](https://cogore.com/learn) define capacity, caching and the other terms the cache and server estimates rely on.

## What do current latency and throughput numbers look like?

The latency and throughput figures to use are the simulator's published numbers at cogore.com/numbers, read off in ms and req/s.

| Row | What you compare it with | What a gap tells you |
| --- | --- | --- |
| Memory read | Cache hit path | A hit costs far less than any network hop |
| SSD or NVMe random read | Database read on a miss | Sets the storage floor per miss |
| Same-datacenter round trip | Calls between your own parts | Each sequential hop adds this much |
| Cross-region round trip | Users or replicas in another region | Rules out chatty cross-region calls |
| Req/s, one server | Your peak req/s | Peak divided by this gives server count |
| Req/s, cache part and database part | Hit traffic and miss traffic | The smaller limit saturates first |

Copy each figure with its unit from cogore.com/numbers into your own estimate. They're the simulator's numbers, so they won't match one cloud provider exactly. A real deployment needs its own measurements.

Use the SSD or NVMe random read as the storage cost of each database read on a miss. Every network hop costs the published same-datacenter or cross-region round trip, and calls made in sequence add one round trip each.

The per-part capacity figures (req/s for a server, a cache part and a database part) drive every saturation check. Divide peak req/s by a part's capacity. A result above 1.0 means that part saturates first.

The latency rows decide whether a design can meet a p99 target in ms. The throughput rows decide how many parts a design needs and which one fails first.

## What do back of the envelope estimation examples look like from users to req/s, storage and bandwidth?

A back of the envelope estimation example for a read-heavy URL shortener runs from users to req/s, storage and bandwidth in one chain, where each line uses the result above it. Inputs marked (assumption) are round numbers and describe no real service.

```text
Units: decimal (1 MB = 1,000,000 B), 86,400 s/day

Users:             10,000,000 users/day           (assumption)
Requests per user: 5 redirects/user/day           (assumption)
Read-to-write:     100 : 1                        (assumption)
Reads per day:     10,000,000 x 5 = 50,000,000 req/day
Writes per day:    50,000,000 / 100 = 500,000 req/day
Average reads:     50,000,000 / 86,400 = 579, round to 600 req/s
Average writes:    500,000 / 86,400 = 5.8, round to 6 req/s
Peak factor:       3                              (assumption)
Peak reads:        600 x 3 = 1,800 req/s
Peak writes:       6 x 3 = 18 req/s
Records per day:   500,000 records/day
Bytes per record:  500 B                          (assumption)
Storage per day:   500,000 x 500 B = 250 MB/day
Storage per year:  250 MB x 365 = 91,250 MB = 91 GB/yr
Retention:         5 years                        (assumption)
Storage kept:      91 GB x 5 = 456 GB
Response size:     500 B                          (assumption)
Peak bandwidth:    1,800 x 500 B = 900,000 B/s = 0.9 MB/s
```

In back of the envelope estimation examples, the order of the lines is the method. The first lines state what you estimate (redirects and link creation) and the assumptions. The middle lines break the problem into reads, writes and records, and the last lines are the checks.

Check the average req/s line before you move on. The division by 86,400 is where a slipped zero turns 600 req/s into 6,000 req/s, and storage and bandwidth then inherit the error.

Dividing 50,000,000 by 100,000 (a rough 86,400) gives 500, which agrees with 579 to the nearest hundred.

Then compare the result with one part. Assume one database answers 1,000 req/s, and swap in the figure from cogore.com/numbers. The 1,800 peak reads/s exceed that, so the database saturates first, while 456 GB of storage and 0.9 MB/s of bandwidth are small next to that gap.

## How much cache memory do you need, and how much load still reaches the database?

A cache needs roughly the memory of your hot records, and the database still serves every request the cache misses. The estimate decides between designs: cache or no cache, one cache node or two.

Assume 2,000 req/s at peak, 10 million hot links, 500 bytes per record and a 90% hit ratio. Assume a database part answers 1,000 req/s, and replace that figure with the published limit for your part at cogore.com/numbers.

```text
working set  = 10,000,000 records x 500 B = 5,000,000,000 B = 5 GB
cache size   = 5 GB x 1.5 headroom (assumption) = 7.5 GB
hit ratio    = 90% (assumption)
misses       = 2,000 req/s x (1 - 0.90) = 200 req/s
database     = 200 req/s of 1,000 req/s = 20% used

no cache     : 2,000 req/s reach the database, it can answer 1,000. Fails.
cold cache   : hit ratio 0%, so 2,000 x (1 - 0) = 2,000 req/s. Fails.
```

No cache is the cheapest and simplest design, and it fails at 2x the database limit. A cache passes with 5x headroom, at the cost of memory and a new way to fail.

That failure shows up after a restart. The hit ratio drops to 0%, and the full peak lands on the database until the cache refills. Warm the cache before it takes traffic, or shed load until it refills.

Two cache nodes limit the damage. If one restarts, half the keys miss: 1,000 req/s from the cold node plus 100 req/s from the warm one is 1,100 req/s.

That's still over 1,000 req/s, so warming matters even with two nodes. Check each node against its own request limit in the cache's benchmark documentation.

Database load is sensitive to the 90% hit ratio. At 80%, misses double to 400 req/s. At 50%, they reach 1,000 req/s and the database saturates.

Eviction policy can lower the effective hit ratio, because a large cold scan can push hot records out of an LRU cache. The [LRU vs LFU comparison](https://cogore.com/vs/lru-vs-lfu) runs a nightly scan of 1 million cold keys through both policies.

Choosing a write policy adds another trade-off, shown in [cache-aside vs write-through](https://cogore.com/vs/cache-aside-vs-write-through).

## How many servers does the load need, and what does it cost per month?

Three app servers carry a 2,000 req/s peak, and adding one cache node makes the design pass at 210 USD/mo. Each part limit and price is an assumed round number that matches no one cloud provider. The simulator's own per-server limits, per-database limits and part prices are at cogore.com/numbers, so swap them in.

Assume an app server answers 1,000 req/s and costs 40 USD/mo. Assume a database answers 1,000 req/s and costs 60 USD/mo, and a cache node answers 10,000 req/s and costs 30 USD/mo. Peak is 2,000 req/s with a 90% hit ratio.

1. Set the headroom rule: run every part at no more than 70% of its limit at peak. The peak factor is a guess, and latency climbs before a part fails, so dividing by the full limit leaves no room for a wrong guess.

2. Divide peak by usable capacity.

```text
usable per server = 1,000 req/s x 0.70 = 700 req/s
servers           = 2,000 req/s / 700 req/s = 2.86 -> 3 servers
load per server   = 2,000 req/s / 3 = 667 req/s (67% of limit)
```

3. Find the database load and the cost of each design.

```text
no cache:   DB load = 2,000 req/s
with cache: DB load = 2,000 req/s x (1 - 0.90) = 200 req/s
no cache:   3 x 40 + 60      = 180 USD/mo
with cache: 3 x 40 + 30 + 60 = 210 USD/mo
```

4. Compare the designs and name what saturates first.

| Design | Parts | USD/mo | Saturates first at peak, and failure mode |
|---|---|---|---|
| A: no cache | 3 servers, 1 database | 180 | Database: 2,000 req/s arrive, it answers 1,000. Requests queue and time out. |
| B: cache | 3 servers, 1 cache node, 1 database | 210 | App servers at 67%. The database sits at 200 req/s (20%). |

Design A costs 30 USD/mo less and fails its target. Design B is the cheaper one that passes.

5. Test the assumptions. If peak is 2x higher, 4,000 req/s needs 4,000 / 700 = 5.7, so 6 servers, and the database still sees only 400 req/s. If the hit ratio drops to 50%, the database sees 2,000 x 0.50 = 1,000 req/s, which is 100% of its limit. The miss ratio moves database load five times (10% to 50%), more than any other input.

6. Confirm in the sandbox. Build both designs at cogore.com/sandbox and compare the busiest part with your table.

## How does a write-heavy design change the arithmetic?

Fan-out on write saturates the write path first, because every post becomes one stored copy per follower. Reading a home timeline becomes a single cheap lookup, and each post becomes expensive.

Fan-out on read reverses the trade. It stores the post once, so writes are cheap, and it gathers posts from every followed account at read time.

Take one account with 900,000 followers: a single post becomes 900,000 timeline writes. The posting rate, follower count and node limit in the arithmetic are assumptions.

```text
Assume: 5,000,000 posts/d, 200 followers per average account,
        one store node accepts 10,000 writes/s
Posts/s       = 5,000,000 posts/d / 86,400 s/d = 58 posts/s
Average case  = 58 posts/s x 200 followers = 11,600 timeline writes/s
Hot account   = 1 post x 900,000 followers = 900,000 timeline writes
In 10 s       = 900,000 / 10 s = 90,000 timeline writes/s
Check         = 90,000 / 10,000 = 9x one node; average = 1.2x
```

The average says two nodes. The hot account says nine for those 10 s, or a 90 s backlog on one node (900,000 / 10,000 writes/s). One input sets the peak, and the mean hides it.

If the posting rate is off by 2x, the average case doubles to 23,200 writes/s. The hot-account burst doesn't change, because it depends only on followers.

A common fix is to fan out on write for ordinary accounts and on read for accounts above a follower threshold. The cost is a merge step on every read for users who follow such accounts, which adds latency there.

## What happens to a back of the envelope estimation when an assumption is 2x or 3x off?

A back of the envelope estimation that is 2x or 3x off still picks the right design, unless the wrong assumption is the one that decides the verdict. Rerun the URL shortener with changed inputs: the 2,000 req/s peak and 90% hit ratio carry over, and the database limit of 1,000 req/s is an assumed round number.

| Assumption changed | Arithmetic | Database load | Verdict (limit 1,000 req/s) |
|---|---|---|---|
| None | 2,000 x 10% | 200 req/s | Pass |
| Peak 2x | 4,000 x 10% | 400 req/s | Pass |
| Peak 3x | 6,000 x 10% | 600 req/s | Pass |
| Hit ratio 80% | 2,000 x 20% | 400 req/s | Pass |
| Hit ratio 70% | 2,000 x 30% | 600 req/s | Pass |
| Peak 2x and hit ratio 70% | 4,000 x 30% | 1,200 req/s | Fail |
| Peak 3x and hit ratio 70% | 6,000 x 30% | 1,800 req/s | Fail |

Storage, bandwidth and req/s move in a straight line. Double the records per day and the stored GB double; triple the peak and peak req/s triple.

Database load swings harder because it scales with the miss ratio. Dropping the hit ratio from 90% to 80% moves misses from 10% to 20% of peak, so the load reaching the database doubles. A 10-point slip in one percentage does the work of a 2x traffic error.

Two errors multiply. Peak 3x with a 70% hit ratio sends 1,800 req/s to the database, 9x the baseline 200 req/s.

The decision to add a cache survives a 2x error in either input, because the database stays under 1,000 req/s. Both errors at once break it, and the fix is a larger cache or a second database node.

Write each uncertain input as a range: peak 2,000 to 6,000 req/s, hit ratio 70% to 90%. Run the arithmetic at the bad end of each range, then look hardest at the assumption that flips the verdict. For the URL shortener it's the hit ratio: at 70%, the database fails once peak passes about 3,333 req/s (1,000 / 0.30).

## Frequently asked questions

### Is QPS the same as req/s?

QPS and req/s both count requests per second. QPS usually means queries sent to a database or search service, while req/s counts requests to any part. Pick one unit for the whole estimate and state what it counts.

### Does an estimate replace a load test?

An estimate picks a design and a target before anything exists, and a load test measures the built system against that target. Run the test once you have code, then compare its numbers with your estimate.

### How many significant digits should an estimate carry?

Carry one or two. Your inputs are round assumptions, so extra digits claim precision they don't have: write 2,000 req/s instead of 1,987 req/s.

### What do I do when I don't know the read-to-write ratio?

Run the estimate at two ratios, one read-heavy and one write-heavy, and compare the results. If the same design passes at both, the ratio doesn't matter. If one fails, measure that ratio first.

## Test your next set of numbers on a live board

A deterministic simulator can check a back of the envelope estimation by running the design. As [Cogore's About page](https://cogore.com/about) puts it, the same design always gets the same result, so a gap between your number and the run points at an assumption rather than at noise.

Build a URL shortener in the [sandbox](https://cogore.com/sandbox): app servers, one cache node and one database, with part limits and prices from cogore.com/numbers. Run it at your peak req/s and compare the busiest part with your estimate. If the database load differs from your figure, check the hit ratio first.

At work, run your own assumptions before the design review. For interview practice, work back of the envelope estimation examples against a timer.

Every one of these back of the envelope estimation examples keeps one habit: state assumptions, compute peak, compare with one part's limit, and end by naming the part that saturates first.

[Play level 1](https://cogore.com/play/signal-01).

## Sources

[NIST Reference on Constants, Units, and Uncertainty…](https://physics.nist.gov/cuu/Units/binary.html) · [LRU vs LFU](https://cogore.com/vs/lru-vs-lfu) · [About Cogore](https://cogore.com/about)
