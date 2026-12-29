---
description: What is a thundering herd problem? Many clients hit one resource at once and overload it. Learn the 4 triggers and pick the cheapest fix for each. Try it free.
faq:
  - answer: "In the cache case, a cache stampede and a thundering herd describe the same event: a hot entry expires and many requests miss together. The original operating system sense is narrower, where many threads are woken but only one can proceed."
    question: Is a cache stampede the same thing as a thundering herd?
  - answer: Redis keys expire together only when they share the same deadline. Redis expires keys in two ways, passive and active, and adding random jitter to each TTL spreads the deadlines apart so the keys do not all expire at the same moment.
    question: Do Redis keys expire all at once?
  - answer: "A retry after a timeout is safe only if repeating the request has no extra effect and the delay is randomized. Equal delays keep clients in step, so each client's backoff should include jitter, which spreads the retries out over time."
    question: Is it safe to retry after a timeout?
image: /blog/thundering-herd-problem/featured-d3596b000c1d.webp
image_alt: Illustration for What is a thundering herd problem and how to fix it
publishDate: "2026-12-02"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/thundering-herd-problem#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q7799163\",\"@type\":\"Thing\",\"description\":\"resource allocation problem in computer science\",\"name\":\"Thundering herd problem\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Thundering_herd_problem\",\"https://www.wikidata.org/wiki/Q7799163\",\"https://www.google.com/search?kgmid=/m/03_s0c\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1052698\",\"@type\":\"Thing\",\"description\":\"clock deviation from perfect periodicity\",\"name\":\"Jitter\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Jitter\",\"https://www.wikidata.org/wiki/Q1052698\",\"https://www.google.com/search?kgmid=/m/0bb8g\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q5015984\",\"@type\":\"Thing\",\"description\":\"parallel computing failure\",\"name\":\"Cache stampede\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_stampede\",\"https://www.wikidata.org/wiki/Q5015984\",\"https://www.google.com/search?kgmid=/m/0hn8xj0\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-02\",\"description\":\"What is a thundering herd problem? Many clients hit one resource at once and overload it. Learn the 4 triggers and pick the cheapest fix for each. Try it free.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"In the cache case, a cache stampede and a thundering herd describe the same event: a hot entry expires and many requests miss together. The original operating system sense is narrower, where many threads are woken but only one can proceed.\"},\"name\":\"Is a cache stampede the same thing as a thundering herd?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Redis keys expire together only when they share the same deadline. Redis expires keys in two ways, passive and active, and adding random jitter to each TTL spreads the deadlines apart so the keys do not all expire at the same moment.\"},\"name\":\"Do Redis keys expire all at once?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A retry after a timeout is safe only if repeating the request has no extra effect and the delay is randomized. Equal delays keep clients in step, so each client's backoff should include jitter, which spreads the retries out over time.\"},\"name\":\"Is it safe to retry after a timeout?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q5300\",\"@type\":\"Thing\",\"description\":\"central computer component that executes instructions\",\"name\":\"Central processing unit\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Central_processing_unit\",\"https://www.wikidata.org/wiki/Q5300\",\"https://www.google.com/search?kgmid=/m/01lr2\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\",\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q307505\",\"@type\":\"Thing\",\"description\":\"Linux-specific system call\",\"name\":\"Epoll\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Epoll\",\"https://www.wikidata.org/wiki/Q307505\",\"https://www.google.com/search?kgmid=/m/0crcz68\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q14579\",\"@type\":\"Thing\",\"description\":\"Unix-like operating system kernel, basis for all Linux operating systems\",\"name\":\"Linux kernel\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Linux_kernel\",\"https://www.wikidata.org/wiki/Q14579\",\"https://www.google.com/search?kgmid=/m/04pm6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\",\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q121366924\",\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]}],\"name\":\"What is a thundering herd problem and how to fix it\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/UQQGOgKn1jP-lUpXMEohEyPXbjga9S2k.webp\"},\"url\":\"https://cogore.com/blog/thundering-herd-problem\"},{\"@id\":\"https://cogore.com/blog/thundering-herd-problem#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q7799163\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1052698\"},{\"@id\":\"https://www.wikidata.org/wiki/Q5015984\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"RFC 5861: HTTP Cache-Control Extensions for Stale Content\",\"url\":\"https://www.rfc-editor.org/rfc/rfc5861\"},{\"@type\":\"CreativeWork\",\"name\":\"Thundering herd problem - Wikipedia\",\"url\":\"https://en.wikipedia.org/wiki/Thundering_herd_problem\"},{\"@type\":\"CreativeWork\",\"name\":\"epoll_ctl(2) - Linux manual page\",\"url\":\"https://man7.org/linux/man-pages/man2/epoll_ctl.2.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Scaling Memcache at Facebook (NSDI 2013)\",\"url\":\"https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf\"},{\"@type\":\"CreativeWork\",\"name\":\"singleflight package - golang.org/x/sync/singleflight\",\"url\":\"https://pkg.go.dev/golang.org/x/sync/singleflight\"},{\"@type\":\"CreativeWork\",\"name\":\"Distributed Locks with Redis\",\"url\":\"https://redis.io/docs/latest/develop/clients/patterns/distributed-locks/\"},{\"@type\":\"CreativeWork\",\"name\":\"About | Cogore\",\"url\":\"https://cogore.com/about\"},{\"@type\":\"CreativeWork\",\"name\":\"EXPIRE | Docs - Redis\",\"url\":\"https://redis.io/docs/latest/commands/expire/\"},{\"@type\":\"CreativeWork\",\"name\":\"Timeouts, retries and backoff with jitter - AWS Builders' Library\",\"url\":\"https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-02\",\"description\":\"What is a thundering herd problem? Many clients hit one resource at once and overload it. Learn the 4 triggers and pick the cheapest fix for each. Try it free.\",\"headline\":\"What is a thundering herd problem and how to fix it\",\"image\":\"https://api.birchseek.com/m/UQQGOgKn1jP-lUpXMEohEyPXbjga9S2k.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/thundering-herd-problem#webpage\"},\"keywords\":[\"what is a thundering herd problem\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/thundering-herd-problem#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q5300\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"},{\"@id\":\"https://www.wikidata.org/wiki/Q307505\"},{\"@id\":\"https://www.wikidata.org/wiki/Q14579\"},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\"},{\"@id\":\"https://www.wikidata.org/wiki/Q121366924\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1653},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - thundering herd
  - cache stampede
  - retry backoff
  - request coalescing
  - load shedding
  - system design
title: What is a thundering herd problem and how to fix it
updatedDate: "2026-12-27"
---

**A thundering herd problem is a burst where every client in a group acts at once on a resource that can't serve them all. In the original OS sense described by [Wikipedia's entry](https://en.wikipedia.org/wiki/Thundering_herd_problem), every woken thread races for one event and only one can proceed; in distributed systems, a cache miss, restart or retry wave sends synchronized requests to one backend. The two fixes are to spread the starts with random jitter or to share one result so a single request does the work.**

02:47. The cache empties. 3,000 req/s now reach a database that answers 600, and checkout p99 climbs past 9 s. The load keeps climbing while the cache tries to refill.

If you hold the pager or you're designing a cache in front of a database, this is your problem. By the end, you'll be able to answer what is a thundering herd problem with real arithmetic, name the trigger and pick the cheapest fix that still passes.

> **Key Takeaways**
> - The overload outlasts the trigger: 3,000 req/s against 600 req/s of capacity leaves 2,400 req/s unserved.
> - Backoff without jitter keeps clients in step: equal delays make failed clients retry together.
> - Every fix has a cost: [stale-while-revalidate](https://www.rfc-editor.org/rfc/rfc5861) accepts stale answers for a set window, and coalescing needs one shared hot key.
> - Match the fix to the trigger: expiry, restart and retry storms need different ones.

## What is a thundering herd problem?

A thundering herd problem happens when many processes or requests are triggered at the same moment to compete for one resource that can serve only a few. The name covers an operating system case and a distributed systems case.

![Illustration for What is a thundering herd problem?](/blog/thundering-herd-problem/image-1-0c5568f8ec66.webp)

[Wikipedia describes the OS case](https://en.wikipedia.org/wiki/Thundering_herd_problem) this way: many processes or threads are awakened at once, "only one process is able to respond to the event," and the rest go back to sleep after burning CPU.

Linux documents a fix. The [epoll_ctl(2) man page](https://man7.org/linux/man-pages/man2/epoll_ctl.2.html) says that when several epoll file descriptors watch the same target file, the default without `EPOLLEXCLUSIVE` is for all of them to receive an event. The flag, available since Linux 4.5, lets one or more receive it instead.

With 8 worker threads, each holding its own epoll set on one listening socket, one connection can wake all 8. Seven of them find nothing to accept.

The cache case has a published engineering account in the [NSDI 2013 memcache paper](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf), which says a thundering herd happens when a specific key sees heavy read and write activity, so many reads fall to the costlier path.

The same name fits both. In each case, actors move together on a resource with a narrow bottleneck: one accept slot, or one database. That's the core of a thundering herd problem, whatever layer it shows up in.

## What happens to a database when the cache empties at 2,000 req/s?

When the cache empties at 2,000 req/s, every request reaches the database, and a database that answers 1,000 req/s saturates at once.

The scenario assumes a 95% hit ratio, a 1 s client timeout and a cache refill that takes 10 s. These are chosen inputs, not measurements.

```text
Normal: 2,000 x (1 - 0.95) = 100 req/s reach the DB (10% of capacity)

00:00  cache empties, 2,000 req/s reach the DB
       backlog grows 2,000 - 1,000 = 1,000 req/s
00:01  backlog 1,000, wait 1 s, p99 at the timeout
       requests start failing
00:10  backlog 10,000, wait 10 s, cache refilled
       arrivals 100 req/s, drain 1,000 - 100 = 900 req/s
00:21  10,000 / 900 = 11 s, queue clear
```

The database is the saturating part. Its backlog grows by arrival rate minus capacity, 1,000 req/s here, so the wait reaches the 1 s timeout at 00:01 and requests start failing.

The overload lasts about 21 s for a 10 s trigger, because the backlog drains at only 900 req/s. Clients that retry add load and stretch it further. That's why a thundering herd problem doesn't end when the cache comes back.

Before 00:00, the 95% hit ratio held the database at 10% of capacity. The [caching concept page](https://cogore.com/learn/caching) shows how that ratio is set.

## What triggers a thundering herd problem, and why does it outlast the trigger?

A herd starts from one of four triggers and outlasts all of them, because the overloaded database can't refill the cache and timeouts feed retries. The burst often follows a cache expiry, a lock release or a service recovery.

Each trigger has its own fix:

- Key expiry: many hot keys expire together. Add jitter to the expiry times and coalesce duplicate misses.
- Cache restart or cold start: the cache is empty. Warm it before it takes traffic.
- Service recovery: every client reconnects at once. Spread reconnects and rate limit them.
- Retry storms: failed calls come back. Cap retries and add a circuit breaker.

Backoff alone doesn't break the lockstep. If 1,000 clients fail together and all wait 1 s, then 2 s, then 4 s, they still retry together at the same instants.

A random delay on each client spreads them out.

The loop works like this. At 2,000 req/s against a database that answers 1,000 req/s, misses queue and answers pass the 1 s timeout. Clients retry, the refill never finishes, and the cache stays empty.

[Backpressure](https://cogore.com/learn/backpressure) tells callers to slow down and cuts the loop.

## How do you fix a thundering herd problem, and what does each fix cost?

You stop a thundering herd by matching one fix to each trigger, and every fix costs something: latency, freshness, a lock round trip or errors returned to callers.

| Fix | Trigger it answers | Cost | Failure mode |
| --- | --- | --- | --- |
| Expiry jitter | Synchronized expiry | Random offset per TTL | Nothing for a cold start |
| Request coalescing | Misses on one hot key | One in-flight call per key | Per process unless shared |
| Refresh lock | Hot key expiry | One lock round trip | Dead holder, key stays stale |
| Stale-while-revalidate | Expiry | Old data served | Staleness for the window |
| Backoff with jitter | Retry storms | Slower client recovery | Without jitter, clients stay in step |
| Load shedding, rate limiting | Any overload | Errors returned | Rejected callers fail |

Your targets and budget decide which set to combine. Don't add every fix at once. You can't tell which one helped if they all land together.

[Go's singleflight documentation](https://pkg.go.dev/golang.org/x/sync/singleflight) says `Do` is "making sure that only one execution is in-flight for a given key at a time." That holds inside one process, so ten servers still send ten calls.

[Redis documents its lock](https://redis.io/docs/latest/develop/clients/patterns/distributed-locks/) as a key set "only if it does not already exist (NX option)", with an expire (PX option). If the holder dies, nobody refreshes the key until the expire passes.

[RFC 5861](https://www.rfc-editor.org/rfc/rfc5861) lets a cache "serve the response in which it appears after it becomes stale, up to the indicated number of seconds." The bound is the staleness you accept.

The [NSDI 2013 memcache paper](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf) from Facebook introduced "leases to address two problems: stale sets and thundering herds." Its servers hand out a token "only once every 10 seconds per key", so one client refills a key at a time.

For overload, a [token bucket](https://cogore.com/learn/token-bucket) or [load shedding](https://cogore.com/learn/load-shedding) returns errors to some callers so the database survives.

Jitter plus coalescing is the cheapest start. Shedding keeps the database alive through any wave, at the price of errors. A practical order for a thundering herd problem:

- Start with jitter. It's a random offset per TTL.
- Add coalescing for the hot keys that still miss together.
- Keep shedding as the last guard, because it fails some callers on purpose.

## Which design passes at the lowest cost?

The cheapest passing design comes from running one board twice, once without a fix and once with it, and comparing the targets. [Cogore's About page](https://cogore.com/about) says, "The same design always gets the same result," so the fixed run is measured against the original run.

1. Hold the traffic at one rate, for example 3,000 req/s.
2. Run the original board and write down p99, cost in USD/mo and error rate.
3. Add one fix and run again.
4. Swap in a cheaper part and check whether every target still passes.

The About page also says, "A level checks targets, not one answer. Many designs can pass, and a cheaper or faster design earns more stars."

To try the comparison, [open the level map](https://cogore.com/map) and pick a level from either world.

## Frequently asked questions

### Is a cache stampede the same thing as a thundering herd?

In the cache case, the names describe one event: a hot entry expires and many requests miss together. The original operating system sense, recorded on [Wikipedia](https://en.wikipedia.org/wiki/Thundering_herd_problem), is narrower: many woken threads, one can proceed.

### Do Redis keys expire all at once?

Only keys given the same deadline expire together. According to [Redis's EXPIRE documentation](https://redis.io/docs/latest/commands/expire/), Redis expires keys in two ways, passive and active, so random jitter on each TTL spreads the deadlines.

### Is it safe to retry after a timeout?

It is safe only if repeating the request has no extra effect and the delay is randomized. As the [AWS Builders' Library on retries](https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/) explains, equal delays keep clients in step, so add jitter to the backoff.

## Reproduce a thundering herd on a board you can run

To reproduce a thundering herd problem, run the board once without a fix and write down p99, cost in USD/mo and error rate. Then add one fix from the table and run it again: any change in those numbers comes from your fix.

## Sources

[RFC 5861: HTTP Cache-Control Extensions for Stale Content](https://www.rfc-editor.org/rfc/rfc5861) · [Thundering herd problem - Wikipedia](https://en.wikipedia.org/wiki/Thundering_herd_problem) · [epoll_ctl(2) - Linux manual page](https://man7.org/linux/man-pages/man2/epoll_ctl.2.html) · [Scaling Memcache at Facebook (NSDI 2013)](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf) · [singleflight package - golang.org/x/sync/singleflight](https://pkg.go.dev/golang.org/x/sync/singleflight) · [Distributed Locks with Redis](https://redis.io/docs/latest/develop/clients/patterns/distributed-locks/) · [About | Cogore](https://cogore.com/about) · [EXPIRE | Docs - Redis](https://redis.io/docs/latest/commands/expire/). Every other source is linked where the article cites it.

Facts checked on 29 November 2026 against 9 sources.
