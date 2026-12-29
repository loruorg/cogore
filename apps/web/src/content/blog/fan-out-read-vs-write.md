---
description: "Fan out on write copies a post to every follower; fan out on read merges at open. Learn the fan out on read vs write cutoff: writes/s times freshness seconds."
faq:
  - answer: Paginate a fan-out feed with a cursor. Store the score or id of the last item and request the next 20 items older than it. An offset shifts when new posts arrive, so readers see duplicates. In Redis, ZRANGE with BYSCORE, REV and LIMIT does this.
    question: How do I paginate a fan-out feed without duplicates?
  - answer: "Ranking is a separate stage and does not belong to fan out itself. It orders candidates after they are collected. X's algorithm post of March 31, 2023 lists candidate sourcing and ranking as distinct steps, so collecting posts and ordering them are handled one after the other."
    question: Is ranking part of fan out?
  - answer: "In practice, a message queue is needed for fan out on write. A queue absorbs bursts and decouples the post from the timeline writes. The trade-off is late posts: Kafka exposes consumer lag per partition, and a huge account's followers see its post after the backlog drains."
    question: Does fan out on write need a message queue?
image: /blog/fan-out-read-vs-write/featured-794a184e0d1a.webp
image_alt: Illustration for How to choose fan out on read vs write for a feed
publishDate: "2026-11-28"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/fan-out-read-vs-write#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\",\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-28\",\"description\":\"Fan out on write copies a post to every follower; fan out on read merges at open. Learn the fan out on read vs write cutoff: writes/s times freshness seconds.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Paginate a fan-out feed with a cursor. Store the score or id of the last item and request the next 20 items older than it. An offset shifts when new posts arrive, so readers see duplicates. In Redis, ZRANGE with BYSCORE, REV and LIMIT does this.\"},\"name\":\"How do I paginate a fan-out feed without duplicates?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Ranking is a separate stage and does not belong to fan out itself. It orders candidates after they are collected. X's algorithm post of March 31, 2023 lists candidate sourcing and ranking as distinct steps, so collecting posts and ordering them are handled one after the other.\"},\"name\":\"Is ranking part of fan out?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"In practice, a message queue is needed for fan out on write. A queue absorbs bursts and decouples the post from the timeline writes. The trade-off is late posts: Kafka exposes consumer lag per partition, and a huge account's followers see its post after the backlog drains.\"},\"name\":\"Does fan out on write need a message queue?\"}],\"name\":\"How to choose fan out on read vs write for a feed\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/43F6ZlnZVo0Zj6cKqL7KjbcKAtCuTI0D.webp\"},\"url\":\"https://cogore.com/blog/fan-out-read-vs-write\"},{\"@id\":\"https://cogore.com/blog/fan-out-read-vs-write#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"ZADD | Redis\",\"url\":\"https://redis.io/docs/latest/commands/zadd/\"},{\"@type\":\"CreativeWork\",\"name\":\"ZREVRANGE | Redis\",\"url\":\"https://redis.io/docs/latest/commands/zrevrange/\"},{\"@type\":\"CreativeWork\",\"name\":\"ZRANGE | Redis\",\"url\":\"https://redis.io/docs/latest/commands/zrange/\"},{\"@type\":\"CreativeWork\",\"name\":\"About | Cogore\",\"url\":\"https://cogore.com/about\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-28\",\"description\":\"Fan out on write copies a post to every follower; fan out on read merges at open. Learn the fan out on read vs write cutoff: writes/s times freshness seconds.\",\"headline\":\"How to choose fan out on read vs write for a feed\",\"image\":\"https://api.birchseek.com/m/43F6ZlnZVo0Zj6cKqL7KjbcKAtCuTI0D.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/fan-out-read-vs-write#webpage\"},\"keywords\":[\"fan out on read vs write\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/fan-out-read-vs-write#webpage\"},\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1831},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - fan out
  - feed design
  - system design
  - timelines
  - redis
  - hybrid feed
title: How to choose fan out on read vs write for a feed
updatedDate: "2026-12-27"
---

**In fan out on read vs write, fan out on write copies each post into every follower's timeline: a read is one lookup, a post is one write per follower. Fan out on read stores the post once and merges at read time: a read costs many lookups. Hybrids switch by follower count; the cheaper design that still passes the latency target wins.**

You're sizing a follow-based feed: posts, timelines, and a few accounts with huge follower counts. The usual answer to fan out on read vs write is "it depends", and that doesn't help you size anything.

With your own numbers, you can run the capacity arithmetic for both designs on one workload. Then you can find the follower count where push gives way to pull and apply a decision rule built on your read-to-write ratio and follower skew.

> **Key Takeaways**
> - The push/pull cutoff, in followers, equals timeline-write capacity (writes/s) times the freshness target (s).
> - Fan out on read is the simpler choice for a small system and loses once feed reads far outnumber posts.
> - Each design saturates one part first: the fan-out queue on write, the post store and tail latency on read.
> - Deletes and unfollows cost a hybrid one write per follower, or a filter check on every read.

## Fan out on read vs write: how do the two designs differ?

The two designs differ in when the work happens: fan out on write does it when a post is published, and fan out on read does it when a feed opens.

![Illustration for Fan out on read vs write: how do the two designs differ?](/blog/fan-out-read-vs-write/image-1-6b02b1b18970.webp)

| | Push (write) | Pull (read) |
| --- | --- | --- |
| Post time | One write per follower | One write |
| Read time | One lookup | Merge of every followed list |
| Stored data | Copy per follower | One copy per post |
| Saturates first | Fan-out queue | Post store reads |

In Redis, a push timeline is one sorted set per user. Each follower gets `ZADD timeline:{user_id}` with the post time as score, and [the ZADD page](https://redis.io/docs/latest/commands/zadd/) lists "O(log(N)) for each item added".

A read is `ZRANGE timeline:{user_id} 0 19 REV`, listed on [the ZRANGE page](https://redis.io/docs/latest/commands/zrange/) as "O(log(N)+M)". [Redis deprecated ZREVRANGE](https://redis.io/docs/latest/commands/zrevrange/) as of 6.2.0 in favor of this form.

Push stops helping on accounts with huge follower counts: one post becomes that many ZADDs queued behind workers. Pull wins with small follower counts, few reads per post and a need for simplicity. It loses once feeds are read far more often than posts are written.

## What does each design cost under the same load?

At 20 posts/s and 2,000 feed reads/s, pull costs less when each post gets under 40 feed reads, and push costs less above that.

| | Fan out on read | Fan out on write |
| --- | --- | --- |
| Work per feed read | 6 post-list lookups | 1 timeline read |
| Work per post | 1 write | 200 timeline writes |
| Rate at this load | 12,000 post-list reads/s | 6,000 timeline ops/s |
| Part that saturates first | Post store | Fan-out queue and timeline store |
| Bill grows with | Feed reads | Posts times followers |

```text
Assumed inputs for the example, not measurements:
  feed reads = 2,000/s, lookups per read = 6
  posts = 20/s, average followers = 200

Pull: 2,000 reads/s x 6 lookups = 12,000 post-list reads/s
Push: 20 posts/s x 200 followers = 4,000 timeline writes/s
      + 2,000 timeline reads/s = 6,000 ops/s
Cross: reads per post = followers / (lookups - 1) = 200 / 5 = 40
```

Compare each rate with the capacity of the part it hits. Pull sends 12,000 reads/s to the post store, and you can spread them over [read replicas](https://cogore.com/learn/read-replicas). Push sends 4,000 writes/s through the queue and workers.

Push pays for timeline storage and write workers on every post. Pull pays for post-store read capacity on every read. The bills cross where posts/s x followers equals reads/s x (lookups - 1), which is 40 reads per post here.

This load has 2,000 / 20 = 100 reads per post, so push does 6,000 ops/s against 12,000. Push isn't automatically cheaper, though. It wins only if a timeline write costs about the same as a post-list read. If writes cost more, the crossing moves above 40.

Pull fits small systems, or fewer than 40 reads per post. Push fits read-heavy feeds where followers per account stay moderate. The [fan-out on read vs fan-out on write comparison](https://cogore.com/vs/fan-out-on-read-vs-fan-out-on-write) runs both boards on one case.

## What breaks first in each design?

Fan out on write fails at its fan-out workers, and fan out on read fails at the post store and at its slowest lookup.

On the write side, the queue backs up. One post from a huge account creates one timeline write per follower. If an account has 1,000,000 followers and the workers manage 10,000 timeline writes/s, that one post needs 100 s of worker time. Every post queued behind it arrives late until the backlog drains.

Partitions make this worse. One huge fan-out job can hold up every message behind it in the same partition.

Two fixes apply:

- **Backpressure** slows producers when the backlog grows.
- **Partitioning** splits one big job across several workers.

On the read side, tail latency grows with every followed account. A feed read fans out to N followed accounts and waits for the slowest reply, so p99 follows the slowest of N lookups.

Reads also multiply: feed reads/s times N is the post-list reads/s that reach the post store. Once that passes the store's capacity, every feed slows down. It's not just the heavy feeds. The fix is caching recent post lists in front of the store.

The [concept pages](https://cogore.com/learn) cover backpressure, partitioning and caching. To watch a backlog or a hot post store form, rebuild either design in the [sandbox](https://cogore.com/sandbox).

## Fan out on read vs write: which one fits your read-to-write ratio?

The push/pull cutoff in fan out on read vs write is the follower count at which one post's timeline writes take longer than your freshness target, and five steps give you the number.

1. List follower counts by account. Sort accounts by followers and sum the posts/s of the top ones to get the share of posts that come from huge accounts.
2. Measure feed opens per post. Divide feed reads/s by posts/s to get the read-to-write ratio. Count only opens that show the feed, or the ratio comes out too high.
3. Take two inputs: the timeline-write capacity (writes/s) measured on your own workers, and the delay in seconds a follower may wait for a new post.
4. Compute the cutoff. Cutoff = writes/s x freshness seconds, in followers. Accounts above it use pull, the rest use push.
5. Check the post store. Reads from pulled accounts must fit its capacity, or the cutoff just moves the failure.

These inputs are assumptions: 5,000 timeline writes/s, a 10 s freshness target, 2,000 feed reads/s, 3 pulled accounts per feed, and a post store that answers 10,000 reads/s.

```text
cutoff     = 5,000 writes/s x 10 s = 50,000 followers
pull reads = 2,000 feed reads/s x 3 accounts = 6,000 reads/s
check      = 6,000 <= 10,000 reads/s -> passes
```

The decision rule has three branches:

- Low read-to-write ratio and low skew: pull only.
- High ratio and low skew: push only.
- High ratio with a heavy tail of huge accounts: hybrid at the computed cutoff.

Add workers and the cutoff rises, because writes/s grows. That's the lever you control. Recompute it and move accounts back to push, and your pulled reads fall.

## How does a hybrid feed merge, cache and clean up?

A hybrid feed merges a precomputed timeline with live pulls from the biggest accounts at read time, caches those pulls, and skips or repairs entries when users go quiet, delete posts or unfollow.

The read path has three steps. Fetch the reader's stored timeline, pull recent posts from each followed account above the push/pull cutoff, then merge everything by time or score. If you follow 300 accounts and 3 sit above the cutoff, a read is 1 timeline lookup plus 3 post-list lookups.

Those 3 pulled lists are the same for every reader, so cache them, as in a [cache-aside setup](https://cogore.com/vs/cache-aside-vs-write-through). If 2,000 readers/s follow one huge account and the cache entry lives 5 s, the post store sees 1 read per 5 s (0.2 reads/s) instead of 2,000 reads/s. The cost is staleness: a new post can show up to 5 s late.

Inactive users cost write work for nothing. Skip fan-out for users who haven't opened the app within a cutoff you choose (say 30 days), and build their timeline by pulling when they return.

Deletes and unfollows each have two fixes:

| Change | Fix at write time | Fix at read time |
| --- | --- | --- |
| Delete | Remove the post ID from each stored timeline (one write per follower) | Store IDs only and drop any ID the post store no longer returns |
| Unfollow | Delete the entries | Filter entries against the current follow list on every read |

Read-time filtering is the lazy option. It adds a check per entry on each read, but it doesn't need a write per follower.

## Frequently asked questions

### How do I paginate a fan-out feed without duplicates?

Use a cursor, not an offset. Store the score or id of the last item and request the next 20 items older than it. An offset shifts when new posts arrive, so readers see duplicates. In Redis, [ZRANGE with BYSCORE](https://redis.io/docs/latest/commands/zrange/), REV and LIMIT does this.

### Is ranking part of fan out?

Ranking isn't part of fan out. It's a separate stage that orders candidates after they're collected.

### Does fan out on write need a message queue?

In practice, yes. A queue absorbs bursts and decouples the post from the timeline writes.

## Run both feed designs on one board

Start with three numbers from your own system: feed reads/s divided by posts/s, the follower counts of your top accounts, and the timeline writes/s your workers sustain. Multiply that write rate by your freshness target to get the cutoff, then confirm that pulled reads fit the post store.

Test the result on a board before you commit. [Cogore is a system design game](https://cogore.com/blog/cogore-system-design-game) with a deterministic simulator, and [Cogore's about page](https://cogore.com/about) says "the same design always gets the same result", so a push board and a pull board compare cleanly. Run both on the same load, check p99 latency and cost against your targets, and keep the cheaper one that passes. [Play level 1](https://cogore.com/play/signal-01) first.

## Sources

[ZADD | Redis](https://redis.io/docs/latest/commands/zadd/) · [ZRANGE | Redis](https://redis.io/docs/latest/commands/zrange/) · [ZREVRANGE | Redis](https://redis.io/docs/latest/commands/zrevrange/) · [About | Cogore](https://cogore.com/about)

Facts checked on 28 November 2026 against 4 sources.
