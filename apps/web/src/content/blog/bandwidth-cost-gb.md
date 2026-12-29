---
description: What is system design bandwidth cost per GB? Monthly GB minus the free allowance, times the dated per-GB tier price. Learn to convert req/s into USD per month.
faq:
  - answer: "Multiply payload size by req/s to get bytes per second, multiply by the seconds in a month to get decimal GB, subtract any free allowance, then multiply by the provider's per-GB price for that direction and destination. Example: 100 MB/s over 2,592,000 s is 259,200 GB, before the tiers apply."
    question: How do you calculate bandwidth cost per GB?
  - answer: "Assuming 50 KB per response, 2,000 req/s needs a link of about 1.7 Gbps. Multiply payload size by 2,000, then by 8 to convert bytes to bits, which gives 100 MB/s, or 800 Mbps on average. If peak runs 1.5x average, that's 1.2 Gbps, and a 70% target utilization lifts it to about 1.7 Gbps."
    question: How many Gbps do I need for 2,000 req/s?
  - answer: A CDN does not make bandwidth free, because it moves delivered GB onto its own rate card, so the bill shrinks without disappearing. Each cache miss still pulls bytes from your origin. With an assumed 90% hit ratio, 10% of the GB still leaves the origin, and you can test that split in the sandbox.
    question: Does a CDN make bandwidth free?
  - answer: "The same GB can get billed twice in an estimate if you count it once as transfer and again as CDN delivery. Assign each GB to the one path that carried it: 90 GB served from cache belongs on the CDN rate, and only the 10 GB of misses count as origin egress."
    question: Can the same GB get billed twice in an estimate?
image: /blog/bandwidth-cost-gb/featured-8c12dc0bbfee.webp
image_alt: "Illustration for System design bandwidth cost per GB: Req/s to USD"
publishDate: "2026-11-25"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/bandwidth-cost-gb#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q194158\",\"@type\":\"Thing\",\"description\":\"information transmission rate expressed in bits per second\",\"name\":\"Bit rate\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Bit_rate\",\"https://www.wikidata.org/wiki/Q194158\",\"https://www.google.com/search?kgmid=/g/123143l5\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q72588\",\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]}],\"datePublished\":\"2026-11-25\",\"description\":\"What is system design bandwidth cost per GB? Monthly GB minus the free allowance, times the dated per-GB tier price. Learn to convert req/s into USD per month.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Multiply payload size by req/s to get bytes per second, multiply by the seconds in a month to get decimal GB, subtract any free allowance, then multiply by the provider's per-GB price for that direction and destination. Example: 100 MB/s over 2,592,000 s is 259,200 GB, before the tiers apply.\"},\"name\":\"How do you calculate bandwidth cost per GB?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Assuming 50 KB per response, 2,000 req/s needs a link of about 1.7 Gbps. Multiply payload size by 2,000, then by 8 to convert bytes to bits, which gives 100 MB/s, or 800 Mbps on average. If peak runs 1.5x average, that's 1.2 Gbps, and a 70% target utilization lifts it to about 1.7 Gbps.\"},\"name\":\"How many Gbps do I need for 2,000 req/s?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A CDN does not make bandwidth free, because it moves delivered GB onto its own rate card, so the bill shrinks without disappearing. Each cache miss still pulls bytes from your origin. With an assumed 90% hit ratio, 10% of the GB still leaves the origin, and you can test that split in the sandbox.\"},\"name\":\"Does a CDN make bandwidth free?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"The same GB can get billed twice in an estimate if you count it once as transfer and again as CDN delivery. Assign each GB to the one path that carried it: 90 GB served from cache belongs on the CDN rate, and only the 10 GB of misses count as origin egress.\"},\"name\":\"Can the same GB get billed twice in an estimate?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q2493\",\"@type\":\"Thing\",\"description\":\"process of encoding information using fewer bits than the original representation\",\"name\":\"Data compression\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Data_compression\",\"https://www.wikidata.org/wiki/Q2493\",\"https://www.google.com/search?kgmid=/m/0279m\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q495092\",\"@type\":\"Thing\",\"description\":\"measure for the information transmitted per time\",\"name\":\"data transfer rate\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q495092\",\"https://www.google.com/search?kgmid=/g/11b6l286w7\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2593067\",\"@type\":\"Thing\",\"description\":\"cloud storage service offered by Amazon Web Services\",\"name\":\"Amazon S3\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_S3\",\"https://www.wikidata.org/wiki/Q2593067\",\"https://www.google.com/search?kgmid=/m/025tp88\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q483639\",\"@type\":\"Thing\",\"description\":\"form of Internet-based computing, whereby shared resources, software and information are provided to computers and other devices\",\"name\":\"Cloud computing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cloud_computing\",\"https://www.wikidata.org/wiki/Q483639\",\"https://www.google.com/search?kgmid=/m/02y_9m3\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2063\",\"@type\":\"Thing\",\"description\":\"text-based open standard designed for human-readable data interchange\",\"name\":\"JSON\",\"sameAs\":[\"https://en.wikipedia.org/wiki/JSON\",\"https://www.wikidata.org/wiki/Q2063\",\"https://www.google.com/search?kgmid=/m/05cntt\"]}],\"name\":\"System design bandwidth cost per GB: Req/s to USD\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/XID0oTLMjI4KiNIa4ZMmdKqlpHNZRlZk.webp\"},\"url\":\"https://cogore.com/blog/bandwidth-cost-gb\"},{\"@id\":\"https://cogore.com/blog/bandwidth-cost-gb#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q194158\"},{\"@id\":\"https://www.wikidata.org/wiki/Q72588\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"About Cogore\",\"url\":\"https://cogore.com/about\"}],\"dateModified\":\"2026-11-25\",\"datePublished\":\"2026-11-25\",\"description\":\"What is system design bandwidth cost per GB? Monthly GB minus the free allowance, times the dated per-GB tier price. Learn to convert req/s into USD per month.\",\"headline\":\"System design bandwidth cost per GB: Req/s to USD\",\"image\":\"https://api.birchseek.com/m/XID0oTLMjI4KiNIa4ZMmdKqlpHNZRlZk.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/bandwidth-cost-gb#webpage\"},\"keywords\":[\"system design bandwidth cost per GB\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/bandwidth-cost-gb#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q2493\"},{\"@id\":\"https://www.wikidata.org/wiki/Q495092\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2593067\"},{\"@id\":\"https://www.wikidata.org/wiki/Q483639\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2063\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2989},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"scheduling algorithm for network transmissions\",\"name\":\"Token bucket\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Token_bucket\",\"https://www.wikidata.org/wiki/Q386456\",\"https://www.google.com/search?kgmid=/m/046lg1\"]},{\"@type\":\"Thing\",\"description\":\"key element of a service-level agreement\",\"name\":\"Service-level objective\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Service-level_objective\",\"https://www.wikidata.org/wiki/Q3480069\",\"https://www.google.com/search?kgmid=/m/041jvf\"]},{\"@type\":\"Thing\",\"description\":\"American video-sharing platform owned by Alphabet Inc.\",\"name\":\"YouTube\",\"sameAs\":[\"https://en.wikipedia.org/wiki/YouTube\",\"https://www.wikidata.org/wiki/Q866\",\"https://www.google.com/search?kgmid=/m/09jcvs\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - system design
  - bandwidth cost
  - egress pricing
  - cdn
  - capacity estimation
  - caching
title: "System design bandwidth cost per GB: Req/s to USD"
---

**System design bandwidth cost per GB comes down to one formula: monthly cost equals (GB sent per month minus the free allowance) times the provider's per-GB price for that direction and destination, taken from its pricing page and dated. Peak Gbps sizes the link, but total monthly GB sets the bill.**

A design review reaches the bandwidth line and someone reads out a Gbps figure. Nobody's got a dollar figure, because the back-of-the-envelope estimate stopped at req/s times payload size and never reached USD/mo.

Closing that gap takes four unit conversions and a dated price. With them you can turn req/s and payload size into monthly GB and USD, size the link from the peak, pick the levers that cut the bill, and check a design against a cost target.

> **Key Takeaways**
> - 100 MB/s on the wire is 800 Mbps. Dropping the factor of 8 makes the estimate 8x wrong in either direction.
>
> - At 100 MB/s average, a 30-day month moves 259,200 GB (100 × 86,400 × 30 ÷ 1,000).
> - With a CDN in front of the origin, count each GB once, on the path it took.
> - The cheaper design that still meets p99, error rate and the USD/mo cap wins.

## How do you turn req/s into system design bandwidth cost per GB?

Converting req/s and payload size into bandwidth cost per GB takes four conversions in a fixed order: bytes per second, bits per second, GB per month, then USD.

1. Compute the average rate. Multiply req/s by payload size, then convert units. Write the x8 for bits, because link speeds are quoted in bits and bills in bytes.

```text
Assumption: payload = 50 KB per response
2,000 req/s x 50 KB = 100,000 KB/s
100,000 KB/s = 100 MB/s
100 MB/s x 8 = 800 Mbps (average)
```

2. Convert the rate to monthly GB. Use decimal units (1 GB = 1,000 MB) and 30 days of 86,400 s. The 800 Mbps figure sizes the link, while the monthly GB sizes the bill.

```text
30 days x 86,400 s = 2,592,000 s
100 MB/s x 2,592,000 s = 259,200,000 MB
259,200,000 MB / 1,000 = 259,200 GB
```

3. Match the billing unit. Read the provider's billing documentation and note whether its GB means 10^9 bytes or a binary GiB of 1,073,741,824 bytes (1 GiB = 1.073741824 GB). The two differ by 7.4%, enough to move a monthly line item. If the unit is GiB, divide 259,200 GB by 1.073741824 before pricing.

4. Price each tier in sequence. Open the Data Transfer section of the AWS EC2 on-demand pricing page and the S3 pricing page. Pick your region, write down the retrieval date, and copy the internet-out tier sizes, prices and monthly free allowance. Don't apply one flat rate to all 259,200 GB.

```text
billable GB = monthly GB - free allowance F
cost = (tier 1 GB x P1) + (tier 2 GB x P2) + ... 
```

The first tier takes the lesser of its size and the billable GB, and the remainder falls into the next tier.

Assume F = 100 GB, tier 1 = 10,000 GB at 0.10 USD/GB, and tier 2 = everything above at 0.05 USD/GB. These are made-up round numbers, not any provider's prices.

```text
billable = 259,200 - 100 = 259,100 GB
tier 1: 10,000 GB x 0.10 = 1,000 USD
tier 2: 249,100 GB x 0.05 = 12,455 USD
total = 13,455 USD/mo
```

A finished system design bandwidth cost per GB estimate is a total you can reproduce from the dated page, with each tier's GB and subtotal on its own line. Swap in the published figures for your region.

## Why do peak Gbps and monthly GB give different answers?

Peak Gbps and monthly GB give different answers because peak Gbps sizes the link from the busiest second plus headroom, while monthly GB sums every second into the bill. A link can be too small while the bill is low, and a bill can be high while the link idles.

Start from the 100 MB/s average. Assume the busiest second runs at 3x the average and the link should stay under 60% utilization.

```text
Average:   100 MB/s x 8 = 800 Mbps
Peak:      3x (assumed) -> 300 MB/s x 8 = 2,400 Mbps
Headroom:  2,400 Mbps / 0.60 (assumed target) = 4,000 Mbps
Link:      4,000 Mbps = 500 MB/s x 8 = 4 Gbps

Monthly:   100 MB/s x 86,400 s x 30 d = 259,200,000 MB
           / 1,000 = 259,200 GB   (x 8 = 2,073,600 Gb)
```

The link is 4 Gbps because of the peak. The bill covers 259,200 GB because of the average. If the peak ratio rises to 6x with the same average, the link doubles to 8 Gbps (1,000 MB/s x 8) and the monthly volume stays at 259,200 GB.

The two numbers fail in opposite directions.

Put the 2,400 Mbps peak (300 MB/s x 8) on a 1 Gbps link (125 MB/s x 8). 300 MB/s arrive and 125 MB/s leave, so requests queue and time out. Little data moves, so the bill stays small.

Now run the steady 800 Mbps (100 MB/s x 8) over a 10 Gbps link (1,250 MB/s x 8). The link sits at 8% utilization and never saturates. The 259,200 GB still gets billed.

For link and bus capacities to size against, use Cogore's simulator values on [Cogore's numbers page](https://cogore.com/numbers). They are Cogore's own numbers, not any one cloud provider's.

## What sets system design bandwidth cost per GB?

Bandwidth cost per GB is set by five inputs: direction, destination, region, volume tier and the monthly free allowance, so one flat price misleads. Each provider publishes these inputs on its own pricing page, and an estimate should name that page and the date someone read it.

1. Direction. Providers price data leaving their network (egress) separately from data entering it (ingress), and the two rates can differ. A download-heavy API pays the egress rate on nearly every byte it serves.

2. Destination. Traffic to the public internet, to another availability zone, to another region and to a CDN can each carry its own rate. A design that fans out between zones or replicates across regions bills for bytes that never reach a user, so read each destination row separately.

3. Region. The same transfer can have a different rate in each region. Use the rate for the region that hosts the system, not the first region listed.

4. Volume tier. Rates usually fall in steps as monthly volume grows, and each step applies only to the GB inside it. Suppose a provider (assumed here, not any real price list) gives 100 GB free, charges 0.08 USD/GB for the next 9,900 GB and 0.06 USD/GB beyond 10,000 GB. A month of 259,200 GB then costs:

```text
free tier:     100 GB      x 0.00 USD/GB =      0 USD
tier 1:      9,900 GB      x 0.08 USD/GB =    792 USD
tier 2:    249,200 GB      x 0.06 USD/GB = 14,952 USD
total:                                      15,744 USD/mo
effective rate: 15,744 / 259,200 = 0.0607 USD/GB

flat 0.08 USD/GB on 259,100 GB = 20,728 USD/mo (4,984 USD too high)
```

5. Free allowance. A monthly free allowance is subtracted before any tier applies. On the assumed 100 GB allowance, a system that sends 50 GB/mo pays 0 USD and one that sends 500 GB/mo pays 400 x 0.08 = 32 USD/mo.

 The allowance decides the bill for small systems. At 259,200 GB/mo it removes only 8 USD.

Copy the rate, region and read date into the estimate for each provider you compare.

For practice, the simulator's own prices live on [Cogore's published numbers page](https://cogore.com/numbers). They are Cogore's values, not any cloud provider's price list, so a real estimate still needs a dated provider page.

## Which levers cut system design bandwidth cost per GB?

Four levers cut bandwidth cost per GB by changing either the GB sent or the rate applied to them, and each one costs CPU, staleness or miss behavior. All four start from 259,200 GB per month, the 100 MB/s case.

| Lever | Effect on GB | Trade-off |
| --- | --- | --- |
| Cache hit ratio (assumed 90%) | Origin egress 25,920 GB | Staleness, miss storms |
| CDN offload | Moves delivered GB to the CDN's rate card | Origin-to-CDN rule, cache misses |
| Compression (illustrative 30%) | 181,440 GB sent | Assumed 2 ms CPU per request |
| Cheaper path (assumed 20% moved) | 51,840 GB at a lower rate | Latency or complexity |

Cache hit ratio. At an assumed 90% hit ratio, origin egress is 10% of 259,200 GB, or 25,920 GB. If a flush drops the ratio to 50%, origin egress becomes 129,600 GB and the origin sees 50 MB/s (400 Mbps) instead of 10 MB/s (80 Mbps).

A fully cold [cache](https://cogore.com/learn) sends all 100 MB/s (800 Mbps) to the origin. A high ratio costs freshness: longer TTLs raise it and delay updates.

CDN offload. A CDN bills delivered GB by region and volume tier, so read its pricing page, date the figure and check its rule for transfer from your origin to the CDN. A [CDN](https://cogore.com/learn) still fetches every miss from the origin, so a cold edge behaves like a cold cache.

Compression. Assume 30% fewer bytes: 259,200 GB × 0.7 = 181,440 GB.

Assume 2 ms of extra CPU per request at 1,000 req/s (about 100 kB per response). That is 2 CPU-seconds per second, or 2 vCPU of added load.

Cheaper path. Assume 20% of traffic, 51,840 GB, can leave the priciest destination for a path that costs less per GB. At an assumed 0.09 USD/GB against 0.02 USD/GB, that saves 51,840 × 0.07 = 3,628.80 USD/mo.

The cost is a longer route, a second integration to run, or both.

### Double counting

The most frequent estimate error bills the same GB twice: once as origin transfer and once as CDN delivery. Assume 0.09 USD/GB for origin egress and 0.085 USD/GB for CDN delivery.

```text
Wrong:     259,200 GB × 0.09  = 23,328.00
         + 259,200 GB × 0.085 = 22,032.00
         = 45,360.00 USD/mo
Corrected: 259,200 GB × 0.085 = 22,032.00 (viewers get CDN GB)
         + 25,920 GB × 0.09   =  2,332.80 (only misses reach origin)
         = 24,364.80 USD/mo
```

If the CDN's published rule waives origin-to-CDN transfer, the second line is 0 and the total is 22,032.00 USD/mo. The wrong total overstates cost by 20,995.20 USD/mo, or 86% over the corrected figure.

Each lever fits a different workload. A higher cache hit ratio suits read-heavy data that tolerates staleness, and CDN offload suits large objects sent to many regions.

Compression pays on text and JSON payloads when spare CPU exists. A cheaper path fits bulk traffic that is not latency sensitive.

## How do an API and a video system differ in bandwidth cost?

An API and a video system differ in bandwidth cost because the API runs out of request capacity long before it runs out of link, while video runs out of link and budget first.

| Criterion | Small-payload API | Video delivery |
| --- | --- | --- |
| Load | 20,000 req/s at 500 B | 1,000 viewers at 5 Mbps |
| Peak rate | 80 Mbps | 5 Gbps |
| Monthly GB | 25,920 GB | 270,000 GB |
| USD/mo at 0.05 USD/GB | 1,296 USD/mo | 13,500 USD/mo |
| Saturates first | Request handling or origin | Link and egress bill |

Every input in both cases is assumed, and 0.05 USD/GB is an assumed flat rate, not any provider's price. A real estimate swaps in a dated rate from a pricing page and applies free allowances and volume tiers.

Scenario A is an API at an assumed 20,000 req/s with an assumed 500 B response. That is 20,000 × 500 B = 10 MB/s, and × 8 gives 80 Mbps. Over a 30-day month (2,592,000 s) it moves 10 MB/s × 2,592,000 s = 25,920 GB, or 1,296 USD/mo at the assumed rate.

On a 1 Gbps link, 80 Mbps is 8% utilization, so the link idles. If the origin can answer 15,000 req/s (an assumed capacity), 5,000 req/s queue or fail while the bandwidth line stays small.

Scenario B is video delivery with 1,000 concurrent viewers at an assumed 5 Mbps each. That is 5,000 Mbps, or 5 Gbps, which is 625 MB/s.

Assume that load holds 4 hours a day: 625 MB/s × 14,400 s = 9,000,000 MB, or 9,000 GB per day. Over 30 days that is 270,000 GB, or 13,500 USD/mo.

A 1 Gbps link receives 5 Gbps of demand, so 4 Gbps has nowhere to go. Viewers see stalls before any server runs hot, and the bill grows with every extra viewing hour.

The peak rate differs by 62.5x (5 Gbps against 80 Mbps) while the monthly volume differs by about 10.4x. The API's cost tracks request count, and video's cost tracks bytes per viewer-hour.

For the API, spend on origin capacity, [caching](https://cogore.com/learn) and [load shedding](https://cogore.com/learn), since the link is not the limit.

For video, spend on CDN offload, lower bitrates and a cheaper delivery path, since bytes drive the bill. You can test a CDN-versus-origin layout in the [Cogore sandbox](https://cogore.com/sandbox) and keep the cheaper board that still meets its targets.

## What happens when a link or origin saturates?

A link or origin saturates when the rate arriving exceeds the capacity leaving, so the excess waits in a queue until p99 climbs and requests start to fail. Assume a 1 Gbps link carrying the video load.

```text
Rate in:       1,000 viewers x 5 Mbps = 5,000 Mbps = 5 Gbps
Capacity out:  1 Gbps (assumed link)
Excess:        4 Gbps with nowhere to go
```

1. Compare rate in with capacity out. Take link capacities from the links table at [cogore.com/numbers](https://cogore.com/numbers), which holds Cogore's simulator values. Convert bytes to bits (x8) first, or the comparison's off by a factor of 8.

2. Work out the share each user gets. The assumed 1 Gbps link is 1,000 Mbps shared by 1,000 viewers, so each gets 1 Mbps against the 5 Mbps the stream needs. The link's running at 5x its capacity.

3. Read what users see. Packets queue first, so p99 rises. When the queue's full, the link drops requests and users see timeouts and errors.

4. Act before the link saturates. Shed low-priority requests (see [load shedding in the concepts index](https://cogore.com/learn)) or serve repeat content from a cache or CDN. Either one cuts the rate reaching the link.

5. Check the fix against all three targets: p99 latency, error rate and a monthly cost cap in USD/mo. A bigger link can fix p99 and the error rate and still blow the cap.

[Cogore's About page](https://cogore.com/about) says, "A level checks targets, not one answer." The About page also says, "Many designs can pass, and a cheaper or faster design earns more stars."

The simulation is deterministic: "The same design always gets the same result." A change in the result comes from your change to the board.

To test this yourself, build a CDN-versus-origin board in the [sandbox](https://cogore.com/sandbox) and raise the load until a link glows hot. For multi-stage problems such as Dropbox-style sync, see the [system design challenges](https://cogore.com/challenges). To watch an overloaded part first, [play level 1](https://cogore.com/play/signal-01).

## Frequently asked questions

### How do you calculate bandwidth cost per GB?

Multiply payload size by req/s to get bytes per second, multiply by the seconds in a month to get decimal GB, subtract any free allowance, then multiply by the provider's per-GB price for that direction and destination. For example, 100 MB/s over 2,592,000 s is 259,200 GB, before the tiers apply.

### How many Gbps do I need for 2,000 req/s?

Multiply payload size by 2,000, then by 8 to convert bytes to bits. At an assumed 50 KB per response, that's 100 MB/s, or 800 Mbps on average. If peak runs 1.5x average, that's 1.2 Gbps, and a 70% target utilization puts the link at about 1.7 Gbps.

### Does a CDN make bandwidth free?

A CDN moves delivered GB onto its own rate card, so the bill shrinks but doesn't vanish. Each cache miss still pulls bytes from your origin. With an assumed 90% hit ratio, 10% of the GB still leaves the origin, and you can test that split in the [sandbox](https://cogore.com/sandbox).

### Can the same GB get billed twice in an estimate?

It can, if you count it once as transfer and again as CDN delivery. Assign each GB to the one path that carried it: 90 GB served from cache belongs on the CDN rate, and only the 10 GB of misses count as origin egress.

## What should you do next with your bandwidth numbers?

A system design bandwidth cost per GB estimate becomes a design check once it has a date, a price and a pass line. Three steps get it there.

- Today: write payload × req/s in bytes per second. Multiply by 8 for Mbps, then by 2,592,000 seconds (30 days) and divide by 1,000,000,000 for monthly decimal GB.
- This week: open the provider's pricing page and record the per-GB price with its tiers, region and retrieval date. Size the link from the peak rate, not the average.

- Next: pick one lever (cache hit ratio, CDN offload or compression) and test it against p99 latency, error rate and a USD/mo cap. Keep the change only if all three pass.

You can run that check on a board: [play level 1](https://cogore.com/play/signal-01), then open the [level map](https://cogore.com/map) to find the Cache world and test a lever there. A failed run tells you which part saturated, and a rerun costs nothing.

## Sources

[About Cogore](https://cogore.com/about)
