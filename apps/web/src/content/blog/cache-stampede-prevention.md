---
description: Which cache stampede prevention technique fits? Use a lock or single-flight, early expiration, stale data, or jittered TTLs, chosen by failure. Compare costs.
faq:
  - answer: No single technique wins. A lock or single-flight stops duplicate recomputes of one hot key, probabilistic early expiration avoids the miss without a lock, serving stale hides the recompute from callers, and jittered TTLs spread expiry across many keys. Pick by failure mode, tolerable staleness and extra latency.
    question: Which cache stampede prevention technique is best?
  - answer: "A cache stampede, a thundering herd and the dogpile effect all name the same failure: many requests miss one key and rebuild it at once. Vattani, Chierichetti and Lowenstein use the name cache stampede, while other engineers say thundering herd or dogpile effect."
    question: Is a cache stampede the same as the dogpile effect or a thundering herd?
  - answer: A lock built on SETNX still works after the deprecation, because only the command changed. Use SET with the NX option and an expiry, as the Redis SET command page describes, so the lock and its TTL arrive in one atomic step.
    question: Does a lock or SETNX still work if the Redis command is deprecated?
  - answer: The two directives allow a stale response in different situations. stale-while-revalidate lets a cache serve a stale response for a set number of seconds while it refetches, and stale-if-error allows a stale response only when the refetch hits an error. RFC 5861 defines both.
    question: What is the difference between stale-while-revalidate and stale-if-error?
  - answer: "Redis and application caches don't read Cache-Control headers, because the directives apply to HTTP caches such as browsers, CDNs and proxies, which RFC 9111 describes. You build the same idea yourself, for example a soft expiry stored beside a longer hard TTL."
    question: Do the HTTP stale directives apply to a Redis or application cache?
image: /blog/cache-stampede-prevention/featured-b2d9d24e52f1.webp
image_alt: Illustration for How to choose cache stampede prevention by failure
publishDate: "2026-12-21"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/cache-stampede-prevention#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q5015984\",\"@type\":\"Thing\",\"description\":\"parallel computing failure\",\"name\":\"Cache stampede\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_stampede\",\"https://www.wikidata.org/wiki/Q5015984\",\"https://www.google.com/search?kgmid=/m/0hn8xj0\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\",\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-21\",\"description\":\"Which cache stampede prevention technique fits? Use a lock or single-flight, early expiration, stale data, or jittered TTLs, chosen by failure. Compare costs.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"No single technique wins. A lock or single-flight stops duplicate recomputes of one hot key, probabilistic early expiration avoids the miss without a lock, serving stale hides the recompute from callers, and jittered TTLs spread expiry across many keys. Pick by failure mode, tolerable staleness and extra latency.\"},\"name\":\"Which cache stampede prevention technique is best?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A cache stampede, a thundering herd and the dogpile effect all name the same failure: many requests miss one key and rebuild it at once. Vattani, Chierichetti and Lowenstein use the name cache stampede, while other engineers say thundering herd or dogpile effect.\"},\"name\":\"Is a cache stampede the same as the dogpile effect or a thundering herd?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A lock built on SETNX still works after the deprecation, because only the command changed. Use SET with the NX option and an expiry, as the Redis SET command page describes, so the lock and its TTL arrive in one atomic step.\"},\"name\":\"Does a lock or SETNX still work if the Redis command is deprecated?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"The two directives allow a stale response in different situations. stale-while-revalidate lets a cache serve a stale response for a set number of seconds while it refetches, and stale-if-error allows a stale response only when the refetch hits an error. RFC 5861 defines both.\"},\"name\":\"What is the difference between stale-while-revalidate and stale-if-error?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Redis and application caches don't read Cache-Control headers, because the directives apply to HTTP caches such as browsers, CDNs and proxies, which RFC 9111 describes. You build the same idea yourself, for example a soft expiry stored beside a longer hard TTL.\"},\"name\":\"Do the HTTP stale directives apply to a Redis or application cache?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\",\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q72588\",\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q5015977\",\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1052698\",\"@type\":\"Thing\",\"description\":\"clock deviation from perfect periodicity\",\"name\":\"Jitter\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Jitter\",\"https://www.wikidata.org/wiki/Q1052698\",\"https://www.google.com/search?kgmid=/m/0bb8g\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q756100\",\"@type\":\"Thing\",\"description\":\"JavaScript runtime environment\",\"name\":\"Node.js\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Node.js\",\"https://www.wikidata.org/wiki/Q756100\",\"https://www.google.com/search?kgmid=/m/0bbxf89\"]}],\"name\":\"How to choose cache stampede prevention by failure\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/zcz0HWtVTIG1vVo1ZTCbEPkGHHqQdWLJ.webp\"},\"url\":\"https://cogore.com/blog/cache-stampede-prevention\"},{\"@id\":\"https://cogore.com/blog/cache-stampede-prevention#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q5015984\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Optimal Probabilistic Cache Stampede Prevention\",\"url\":\"https://cseweb.ucsd.edu/~avattani/papers/cache_stampede.pdf\"},{\"@type\":\"CreativeWork\",\"name\":\"SET | Docs (Redis)\",\"url\":\"https://redis.io/docs/latest/commands/set/\"},{\"@type\":\"CreativeWork\",\"name\":\"SETNX | Docs (Redis)\",\"url\":\"https://redis.io/docs/latest/commands/setnx/\"},{\"@type\":\"CreativeWork\",\"name\":\"Distributed Locks with Redis (Redis Docs)\",\"url\":\"https://redis.io/docs/latest/develop/clients/patterns/distributed-locks/\"},{\"@type\":\"CreativeWork\",\"name\":\"Scaling Memcache at Facebook (NSDI 2013)\",\"url\":\"https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf\"},{\"@type\":\"CreativeWork\",\"name\":\"singleflight package - golang.org/x/sync/singleflight - Go Packages\",\"url\":\"https://pkg.go.dev/golang.org/x/sync/singleflight\"},{\"@type\":\"CreativeWork\",\"name\":\"Module ngx_http_proxy_module\",\"url\":\"https://nginx.org/en/docs/http/ngx_http_proxy_module.html\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9111: HTTP Caching\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9111\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 5861: HTTP Cache-Control Extensions for Stale Content\",\"url\":\"https://www.rfc-editor.org/rfc/rfc5861\"},{\"@type\":\"CreativeWork\",\"name\":\"About Cogore\",\"url\":\"https://cogore.com/about\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-21\",\"description\":\"Which cache stampede prevention technique fits? Use a lock or single-flight, early expiration, stale data, or jittered TTLs, chosen by failure. Compare costs.\",\"headline\":\"How to choose cache stampede prevention by failure\",\"image\":\"https://api.birchseek.com/m/zcz0HWtVTIG1vVo1ZTCbEPkGHHqQdWLJ.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/cache-stampede-prevention#webpage\"},\"keywords\":[\"cache stampede prevention\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/cache-stampede-prevention#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\"},{\"@id\":\"https://www.wikidata.org/wiki/Q72588\"},{\"@id\":\"https://www.wikidata.org/wiki/Q5015977\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1052698\"},{\"@id\":\"https://www.wikidata.org/wiki/Q756100\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2993},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - caching
  - cache stampede
  - redis
  - single-flight
  - system design
  - ttl jitter
title: How to choose cache stampede prevention by failure
updatedDate: "2026-12-27"
---

**Cache stampede prevention lets only one request recompute an expired hot entry, or makes sure no request has to wait for that recompute. The four techniques are a lock or single-flight, probabilistic early expiration, serving stale data, and jittered TTLs. Pick by failure: one hot entry expiring needs a different fix than a batch of entries that share one TTL and expire at the same moment.**

A popular key expires, and requests that were all hits become misses in the same instant. A database that handled one query per minute for that key now receives hundreds at once.

If you run a cache in front of a database, it's your problem. After reading, you can pick a technique for each failure mode, build a Redis lock that survives a crash, and tell when a fix costs more than the problem.

> **Key Takeaways**
> - A stampede hurts only when it exceeds what the database can answer.
> - A lock is safe only with an atomic SET NX with expiry, an owner token, and a lock TTL longer than the recompute.
> - Probabilistic early expiration needs no lock and no knowledge of request rate, at the price of a few extra recomputes.
> - Single-flight collapses duplicate recomputes inside one process only, so each server still sends its own.

## What does cache stampede prevention have to stop?

Cache stampede prevention has to stop a burst of duplicate work: a hot key expires or is missing, and every request that arrives before the first recompute finishes goes to the database for the same value.

![Illustration for What does cache stampede prevention have to stop?](/blog/cache-stampede-prevention/image-1-15685d67ee1d.webp)

Vattani, Chierichetti and Lowenstein describe it this way in their [cache stampede paper](https://cseweb.ucsd.edu/~avattani/papers/cache_stampede.pdf): when a frequently accessed cache item expires, multiple requests can miss and start regenerating that same item at the same time, which "severely limits the performance of databases and web servers."

Cache-aside, the usual read path for [caching](https://cogore.com/learn/caching), allows this. The application checks the cache, and on a miss it reads the database, writes the value back with a TTL, and returns it.

Nothing in that path tells a second request that a first one is already rebuilding the value. Our [cache-aside vs write-through comparison](https://cogore.com/vs/cache-aside-vs-write-through) runs this path against the other write-path design.

One shared scenario tests every technique. Its figures aren't measurements. They're assumptions:

```text
Assumptions (shared scenario)
- one hot key
- 1,000 req/s for that key
- 500 ms to recompute the value from the database
- a database that answers fewer req/s than a full miss window sends
```

With those assumptions, the load feeds on itself:

1. The key goes missing, so every request for it during the 500 ms recompute is also a miss and sends the same query to the database.
2. Those queries are more than the database can answer each second, so it queues them. Each recompute now takes longer than 500 ms.
3. A longer recompute keeps the key empty longer, so more requests miss, the queue grows, and recomputes slow down again.

To see the loop, build it on an empty [sandbox](https://cogore.com/sandbox) board: clients, a cache, and a database that answers fewer req/s than the clients send. The database part glows hot as the key empties.

## How do you build a Redis lock that survives a crash?

A Redis lock that survives a crash is one atomic SET with NX and an expiry, a random owner token, and a release that deletes the key only while the token still matches. Build it in the order the code runs.

First, acquire the lock in one command. The [Redis SET page](https://redis.io/docs/latest/commands/set/) documents the NX option as "Only set the key if it does not already exist" and offers EX (seconds) and PX (milliseconds) for the expiry.

The [SETNX page](https://redis.io/docs/latest/commands/setnx/) says "this command is regarded as deprecated" and points to SET with NX. Two commands (SETNX, then EXPIRE) aren't atomic: if the client dies between them, the key has no expiry and stays locked for good.

```text
SET lock:product:42 7f3a9c1e NX PX 5000
```

The value is a random owner token. Redis replies OK to the one winner and nil to everyone else. If the recompute takes 500 ms, a 5,000 ms lock TTL leaves room for a slow database.

Second, release with compare-and-delete. The [Redis distributed locks page](https://redis.io/docs/latest/develop/clients/patterns/distributed-locks/) uses a random value so a client avoids "removing a lock that was created by another client".

A plain DEL could delete a second holder's lock after yours expired, so a short Lua script checks the token first.

```text
if redis.call("get", KEYS[1]) == ARGV[1]
then return redis.call("del", KEYS[1])
else return 0 end
```

Third, decide what waiters do. Each choice has a price:

- Bounded wait: poll the cache for a short time. This adds tail latency, up to one recompute time (500 ms) in the scenario.
- Serve stale: return the old value. A stale copy has to exist, and the data is as old as that copy.
- Fail fast: return an error or a fallback. Errors reach callers.

In the running scenario, 500 requests miss together and one recompute runs. The cost is one extra write for the lock, one for the release, and a round trip for every waiter.

Fourth, know how the lock fails. If the holder crashes, the TTL is the only recovery: the key stays locked until it expires, so waiters in this scenario wait up to 5,000 ms, not 500 ms.

If the TTL expires mid-recompute, a second holder starts and duplicate work returns. A longer TTL narrows that window but lengthens the crash delay. The token check keeps the slow first holder from deleting the second holder's lock.

The same distributed locks page also warns that adding a replica as a fallback is not safe because "Redis replication is asynchronous". A failover can hand the lock to a second client while the first still holds it. For a cache refresh, that's only duplicate work. You can live with it.

## Where does single-flight stop working?

Single-flight, the in-process form of cache stampede prevention, stops working at the process boundary. The cache and the edge can also merge duplicate requests, and each reaches one layer further at a different cost.

The [Go documentation for singleflight](https://pkg.go.dev/golang.org/x/sync/singleflight) says golang.org/x/sync/singleflight "provides a duplicate function call suppression mechanism", and `Do` makes sure "only one execution is in-flight for a given key at a time". Duplicate callers wait and receive the same result.

Single-flight adds no cache writes and no network round trip, but it sees only its own process. With 10 app instances and 500 requests missing one key (50 per instance), single-flight cuts 500 recomputes to 10, not 1.

At the cache layer, the NSDI 2013 paper ["Scaling Memcache at Facebook"](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf) introduces leases "to address two problems: stale sets and thundering herds". Its memcached servers are configured "to return a token only once every 10 seconds per key".

The client holding the token recomputes. A request for that key inside the window gets "a special notification telling the client to wait a short amount of time", so waiters pay a pause and a retry round trip. It won't work unless your cache layer supports leases.

At the edge, the [nginx proxy_cache_lock documentation](https://nginx.org/en/docs/http/ngx_http_proxy_module.html) says that when it is enabled, "only one request at a time will be allowed to populate a new cache element". Other requests wait for the response to appear in the cache, up to `proxy_cache_lock_timeout`.

When that time expires, "the request will be passed to the proxied server, however, the response will not be cached." Waiters can add up to the timeout to tail latency. The lock lives in one nginx cache, so a fleet of nginx nodes still sends one origin fetch per node.

## How does probabilistic early expiration avoid the miss?

Probabilistic early expiration avoids the miss by letting each reader decide on its own, shortly before a key expires, whether to recompute it now, with odds that rise as the expiry gets closer.

Vattani, Chierichetti and Lowenstein describe the method in ["Optimal Probabilistic Cache Stampede Prevention"](https://cseweb.ucsd.edu/~avattani/papers/cache_stampede.pdf) (VLDB 2015). The paper's title calls the method optimal.

Two terms control the odds:

- A slower recompute needs an earlier start, so a larger delta makes early recomputes more likely.
- beta is a tuning factor that defaults to 1. A value above 1 favors earlier recomputes.

Each reader works alone. It takes no lock, reads no shared counter and doesn't need to know the request rate. The only extra state is the stored delta for each key.

A reader that volunteers recomputes the value and writes it back with a new expiry. Every other reader keeps getting hits from the old value in the meantime.

In the shared scenario, the hot key takes 0.5 s to recompute and gets 1,000 req/s. Far from expiry, almost no reader volunteers. As expiry closes in, each reader's odds climb.

With that many readers, one volunteers while the old value is still valid. The new value lands before the key can expire, so there's no moment when all 1,000 req/s miss together.

The method has three costs:

- A few keys get recomputed early. That costs extra database queries and extra cache writes.
- Two readers can occasionally volunteer at once. That produces a few duplicate recomputes, not hundreds.
- A cold or flushed key has no old value to serve. Every reader misses, and this method doesn't help in that case.

## When is serving stale data better than waiting?

As cache stampede prevention, serving stale data beats waiting when an old answer costs less than a slow one: callers get the previous value while one request refreshes it.

[RFC 5861](https://www.rfc-editor.org/rfc/rfc5861) defines two HTTP Cache-Control extensions for this. With stale-while-revalidate, caches "MAY serve the response in which it appears after it becomes stale, up to the indicated number of seconds." With stale-if-error, when an error occurs "a cached stale response MAY be used to satisfy the request."

[RFC 9111](https://www.rfc-editor.org/rfc/rfc9111) is the current HTTP caching specification and obsoletes RFC 7234. It says "A cache MUST NOT generate a stale response unless it is disconnected or doing so is explicitly permitted by the client or origin server," and names extension directives such as those in RFC 5861 as that permission.

An application cache can use the same idea: keep the expired value, return it, and let one caller refresh it.

The price is a bound on age. Data can be as old as the TTL plus the stale window, and it stays that old for as long as the refresh takes or keeps failing.

With a 500 ms recompute, callers see hit latency during those 500 ms. They pay up to the stale window in extra data age, and waiters pick up no added tail latency.

Serving stale on a miss needs a retained stale copy. After a first load, an eviction or a flush there's none, so callers wait and you'll still need a lock or single-flight.

Expect one extra background fetch, extra memory for the old value and a second window to tune. Our guide to [cache invalidation strategies](https://cogore.com/blog/system-design-cache-invalidation-strategies) covers how TTLs and deletes combine.

## Which cache stampede prevention technique fits which failure?

Each cache stampede prevention technique fixes one failure and charges a different price, so the choice depends on whether one hot key or many keys are failing.

| Technique | Failure it fixes | Extra work and burden | Waiter tail latency | Staleness |
| --- | --- | --- | --- | --- |
| Do nothing or a larger cache | Cheap recompute, low traffic | None | Rises when the database saturates | None beyond the TTL |
| Single-flight | One hot key, one process | None across hosts, no shared state | Up to one recompute (500 ms) | None |
| Redis lock | One hot key, many processes | Lock write, release, TTL and token upkeep | Bounded wait, or fail fast | None, or stale if served |
| Probabilistic early expiration | One hot key, no lock | Occasional early recompute | None | Refreshed before expiry |
| Serve stale | One hot key, slow recompute | Background refresh, a kept old copy | None | Up to the stale window |
| Jittered TTL | Many keys, flush, cold start | None | None | Average TTL shifts |

Many keys fail together when they share a TTL or start cold. Keys written at the same moment with the same TTL expire at the same moment, and a flush or cold start makes every key miss at once.

A per-key lock still allows one recompute per key, so the load scales with the key count. The spread has to come from jittered TTLs (a random offset added to each TTL), warm-up before traffic arrives, or a cap on recomputes across keys.

Randomized TTLs are another prevention method. Jitter's cheap. It doesn't help one hot key. With a uniform offset added to the base TTL, the average TTL grows by half the offset range.

Run each row against the shared case: a hot key at 1,000 req/s, a 500 ms recompute, and a database that answers fewer req/s than the burst sends.

- Do nothing fails: every miss in the 500 ms gap reaches the database. It suits keys with low traffic or a cheap recompute.
- Single-flight passes in one process, and each extra process sends its own query. Use it for one process, or as a first fix.
- A Redis lock passes with one query, and waiters add up to 500 ms to their latency. It fits several processes that tolerate a short wait.
- Early expiration passes with no waiters and pays for a few early recomputes. Choose it for hot keys when you want no lock.
- Serving stale passes with no added wait and pays in data age. It fits slow recomputes where old data is acceptable.
- Jitter alone fails, because one key has nothing to spread. Its job is bulk loads, flushes and cold starts.

Build this case in the [sandbox](https://cogore.com/sandbox) with clients, a cache, a lock or coalescing step and a database, joined by traces. Then set the targets and compare. You can also find a matching level on the [level map](https://cogore.com/map).

## What happens when the protection fails or is not worth building?

Cache stampede prevention is worth skipping when the key is quiet, and worth backing up when the key is hot, because each technique has a cost and a way to fail.

Skip it in these cases:

- The key is read so rarely that a second request almost never arrives during a recompute. A lock then only adds a write and a delete to every miss.
- The recompute is a primary-key lookup that the database answers in a few milliseconds. The database absorbs the overlap.

A larger cache, or a cheaper layer in front such as a [CDN sized by hit ratio](https://cogore.com/blog/cdn-cache-hit-ratio), can also remove the misses. If the cheaper design still passes, it's the better one.

When the protection fails, each case saturates a different part:

- The lock holder dies. The key stays empty until the lock TTL ends. Waiters hold workers and connections, so the app's worker pool fills first.
- The lock expires mid-recompute. A second caller takes the lock and recomputes too, and the database sees duplicates.
- No stale copy exists. Serving stale has nothing to serve, so every caller waits or misses, and the database takes the full herd.

The fallback is [load shedding](https://cogore.com/learn/load-shedding), a [circuit breaker](https://cogore.com/learn/circuit-breaker) and [backpressure](https://cogore.com/learn/backpressure). Together they cap what reaches the database at a fixed rate.

Failed callers that retry can rebuild the storm, so keep one retry layer with a budget, as our guide to [retry storm prevention](https://cogore.com/blog/system-design-retry-storm-prevention) describes.

## Frequently asked questions

### Which cache stampede prevention technique is best?

No single technique wins. A lock or single-flight stops duplicate recomputes of one hot key, probabilistic early expiration avoids the miss without a lock, serving stale hides the recompute from callers, and jittered TTLs spread expiry across many keys. Pick by failure mode, tolerable staleness and extra latency.

### Is a cache stampede the same as the dogpile effect or a thundering herd?

They name the same failure: many requests miss one key and rebuild it at once. Vattani, Chierichetti and Lowenstein [call it cache stampede](https://cseweb.ucsd.edu/~avattani/papers/cache_stampede.pdf), and other engineers also say thundering herd or dogpile effect.

### Does a lock or SETNX still work if the Redis command is deprecated?

The lock pattern still works, because only the command changed. Use SET with the NX option and an expiry, as the [Redis SET command page](https://redis.io/docs/latest/commands/set/) describes, so the lock and its TTL arrive in one atomic step.

### What is the difference between stale-while-revalidate and stale-if-error?

stale-while-revalidate lets a cache serve a stale response for a set number of seconds while it refetches. stale-if-error allows a stale response only when the refetch hits an error. [RFC 5861](https://www.rfc-editor.org/rfc/rfc5861) defines both.

### Do the HTTP stale directives apply to a Redis or application cache?

They apply to HTTP caches such as browsers, CDNs and proxies, which [RFC 9111](https://www.rfc-editor.org/rfc/rfc9111) describes. Your Redis keys and application code don't read Cache-Control headers, so you build the same idea yourself, for example a soft expiry stored beside a longer hard TTL.

## Reproduce the stampede on a board and fix it

Build the stampede before you add cache stampede prevention. Put a cache in front of a database, let a hot key expire, and watch the database saturate. Then add the cheapest technique that makes every target pass, and run the same board again.

Use the [sandbox](https://cogore.com/sandbox) when you want an empty board.

When the board passes, try a cheaper fix on the same case. On Cogore, [a cheaper or faster design](https://cogore.com/about) earns more stars.

## Sources

[Optimal Probabilistic Cache Stampede Prevention](https://cseweb.ucsd.edu/~avattani/papers/cache_stampede.pdf) · [SET | Docs (Redis)](https://redis.io/docs/latest/commands/set/) · [Distributed Locks with Redis (Redis Docs)](https://redis.io/docs/latest/develop/clients/patterns/distributed-locks/) · [singleflight package - golang.org/x/sync/singleflight - Go…](https://pkg.go.dev/golang.org/x/sync/singleflight) · [Scaling Memcache at Facebook (NSDI 2013)](https://www.usenix.org/system/files/conference/nsdi13/nsdi13-final170_update.pdf) · [Module ngx_http_proxy_module](https://nginx.org/en/docs/http/ngx_http_proxy_module.html) · [RFC 5861: HTTP Cache-Control Extensions for Stale Content](https://www.rfc-editor.org/rfc/rfc5861) · [RFC 9111: HTTP Caching](https://www.rfc-editor.org/rfc/rfc9111). Every other source is linked where the article cites it.

Facts checked on 18 December 2026 against 10 sources.
