---
description: What is the database connection pool size formula? Use at least borrows/s x hold time, at most the lower of two ceilings. Learn to set HikariCP and PgBouncer.
faq:
  - answer: A pool of 10 connections runs at most 10 statements at once. If each borrow holds a connection for 50 ms (0.05 s), the pool serves at most 10 / 0.05 = 200 borrows per second. Further requests wait until a connection frees or connectionTimeout expires, which gives you backpressure to monitor.
    question: How many queries can a pool of 10 connections run at once?
  - answer: "Each replica needs its own pool and its own budget, because max_connections is a per-server setting. PostgreSQL defines it as the maximum number of concurrent connections to the database server. Divide each server's limit across the processes that connect to it, using the same division as for the primary."
    question: Does each read replica get its own connection pool and budget?
  - answer: "Both pool sizing formulas apply in any language. Little's 1961 proof covers the queuing formula L = λW in general, and the budget division uses only server limits and process counts. Setting names differ, so check your driver or pooler documentation."
    question: Do these pool sizing formulas apply outside Java?
image: /blog/database-connection-pool-size-formula/featured-6df6753ff6a4.webp
image_alt: Illustration for How to use a database connection pool size formula
publishDate: "2026-12-30"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/database-connection-pool-size-formula#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1126239\",\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]}],\"dateModified\":\"2026-12-31\",\"datePublished\":\"2026-12-30\",\"description\":\"What is the database connection pool size formula? Use at least borrows/s x hold time, at most the lower of two ceilings. Learn to set HikariCP and PgBouncer.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A pool of 10 connections runs at most 10 statements at once. If each borrow holds a connection for 50 ms (0.05 s), the pool serves at most 10 / 0.05 = 200 borrows per second. Further requests wait until a connection frees or connectionTimeout expires, which gives you backpressure to monitor.\"},\"name\":\"How many queries can a pool of 10 connections run at once?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Each replica needs its own pool and its own budget, because max_connections is a per-server setting. PostgreSQL defines it as the maximum number of concurrent connections to the database server. Divide each server's limit across the processes that connect to it, using the same division as for the primary.\"},\"name\":\"Does each read replica get its own connection pool and budget?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Both pool sizing formulas apply in any language. Little's 1961 proof covers the queuing formula L = λW in general, and the budget division uses only server limits and process counts. Setting names differ, so check your driver or pooler documentation.\"},\"name\":\"Do these pool sizing formulas apply outside Java?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q192490\",\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q850\",\"@type\":\"Thing\",\"description\":\"Open-source relational database management system\",\"name\":\"MySQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/MySQL\",\"https://www.wikidata.org/wiki/Q850\",\"https://www.google.com/search?kgmid=/m/04y3k\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1383412\",\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q617388\",\"@type\":\"Thing\",\"description\":\"theorem in queueing theory\",\"name\":\"Little's law\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Little%27s_law\",\"https://www.wikidata.org/wiki/Q617388\",\"https://www.google.com/search?kgmid=/m/01980v\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q320170\",\"@type\":\"Thing\",\"description\":\"force opposing the flow of fluid through pipes\",\"name\":\"Back pressure\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Back_pressure\",\"https://www.wikidata.org/wiki/Q320170\",\"https://www.google.com/search?kgmid=/m/09x4fb\"]}],\"name\":\"How to use a database connection pool size formula\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/HWAN3pU2OQdC7DaEsmpT94aKllFpChXz.webp\"},\"url\":\"https://cogore.com/blog/database-connection-pool-size-formula\"},{\"@id\":\"https://cogore.com/blog/database-connection-pool-size-formula#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1126239\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Connection Pool Sizing Calculator — HikariCP, Postgres, DB\",\"url\":\"https://top10k.com/tool/connection-pool-sizing\"},{\"@type\":\"CreativeWork\",\"name\":\"Connection Pool Sizing Formulas — DB Pool Guide\",\"url\":\"https://www.database-connection-pooling.com/pool-architecture-algorithm-fundamentals/connection-pool-sizing-formulas/\"},{\"@type\":\"CreativeWork\",\"name\":\"HikariCP README\",\"url\":\"https://github.com/brettwooldridge/HikariCP\"},{\"@type\":\"CreativeWork\",\"name\":\"About Pool Sizing, HikariCP wiki\",\"url\":\"https://github.com/brettwooldridge/HikariCP/wiki/About-Pool-Sizing\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL documentation: Connections and Authentication\",\"url\":\"https://www.postgresql.org/docs/current/runtime-config-connection.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL documentation: PostgreSQL Error Codes\",\"url\":\"https://www.postgresql.org/docs/current/errcodes-appendix.html\"},{\"@type\":\"CreativeWork\",\"name\":\"MySQL 8.0 Reference Manual: Too many connections\",\"url\":\"https://dev.mysql.com/doc/refman/8.0/en/too-many-connections.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Resource Consumption\",\"url\":\"https://www.postgresql.org/docs/current/runtime-config-resource.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Connection Establishment\",\"url\":\"https://www.postgresql.org/docs/current/connect-estab.html\"},{\"@type\":\"CreativeWork\",\"name\":\"MySQL 8.0 Reference Manual: Server System Variables\",\"url\":\"https://dev.mysql.com/doc/refman/8.0/en/server-system-variables.html\"},{\"@type\":\"CreativeWork\",\"name\":\"A Proof for the Queuing Formula: L = λ W\",\"url\":\"https://pubsonline.informs.org/doi/10.1287/opre.9.3.383\"},{\"@type\":\"CreativeWork\",\"name\":\"PgBouncer configuration reference\",\"url\":\"https://www.pgbouncer.org/config.html\"},{\"@type\":\"CreativeWork\",\"name\":\"About Cogore\",\"url\":\"https://cogore.com/about\"},{\"@type\":\"CreativeWork\",\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}],\"dateModified\":\"2026-12-31\",\"datePublished\":\"2026-12-30\",\"description\":\"What is the database connection pool size formula? Use at least borrows/s x hold time, at most the lower of two ceilings. Learn to set HikariCP and PgBouncer.\",\"headline\":\"How to use a database connection pool size formula\",\"image\":\"https://api.birchseek.com/m/HWAN3pU2OQdC7DaEsmpT94aKllFpChXz.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/database-connection-pool-size-formula#webpage\"},\"keywords\":[\"database connection pool size formula\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/database-connection-pool-size-formula#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q192490\"},{\"@id\":\"https://www.wikidata.org/wiki/Q850\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1383412\"},{\"@id\":\"https://www.wikidata.org/wiki/Q617388\"},{\"@id\":\"https://www.wikidata.org/wiki/Q320170\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2393},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"email\":\"contact@cogore.com\",\"image\":{\"@id\":\"https://cogore.com/#logo\"},\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]}],\"legalName\":\"Internet Technology Services LLC\",\"logo\":{\"@id\":\"https://cogore.com/#logo\",\"@type\":\"ImageObject\",\"contentUrl\":\"https://cogore.com/icons/chip-512.png\",\"url\":\"https://cogore.com/icons/chip-512.png\"},\"name\":\"Cogore\",\"sameAs\":[\"https://github.com/zhom/cogore\"],\"url\":\"https://cogore.com/\"}]}"
tags:
  - connection pooling
  - hikaricp
  - pgbouncer
  - littles law
  - postgresql
title: How to use a database connection pool size formula
updatedDate: "2026-12-31"
---

**The database connection pool size formula has [three limits](https://www.database-connection-pooling.com/pool-architecture-algorithm-fundamentals/connection-pool-sizing-formulas/): a demand floor of borrows/s x hold time (s), from Little's Law, and two ceilings. For the database ceiling, start at cores x 2 + effective spindle count (the [HikariCP-cited rule](https://top10k.com/tool/connection-pool-sizing)), then measure; the budget ceiling per process is (max_connections minus reserved) divided by (replicas x workers). Pick the smallest pool that meets your p99, error-rate and connection-budget targets.**

This database connection pool size formula guide is for engineers who raised the pool to 100 connections because a bigger number felt safer, and then watched checkout p99 keep climbing.

You'll compute each limit with units, resolve conflicts between them, and set the matching HikariCP and PgBouncer values.

> **Key Takeaways**
> - Halving hold time halves connections in use, so moving an external call out of a transaction beats adding connections.
> - Tn x (Cm - 1) + 1 is the smallest pool that cannot deadlock. It says nothing about throughput.
> - An oversized pool moves the queue from the pool into the database, where you can't bound it.
> - "Too many connections" means all pools together passed the server's connection budget.

## Why does a bigger pool make checkout slower?

A bigger pool makes checkout slower because a [connection pool](https://cogore.com/learn/connection-pooling) adds no database capacity: it only moves the queue from the application into the database.

![Illustration for Why does a bigger pool make checkout slower?](/blog/database-connection-pool-size-formula/image-1-18b1c808bfb1.webp)

02:47. Checkout p99 is 9 seconds, and 2,000 req/s reach a database that can answer 1,000 req/s. The arithmetic is 2,000 minus 1,000, which leaves 1,000 req/s of unserved work piling up every second.

The part that saturates is database CPU, not the pool. Raising the pool to 200 lets 200 statements compete inside the database at once.

The waiting then moves out of the pool, where you can see it and bound it, and into the database, where you can't.

A small pool queues callers in the application instead. [HikariCP's `connectionTimeout`](https://github.com/brettwooldridge/HikariCP) sets how long a caller waits for a connection, so you can time out, shed load and return fast errors.

That queue is backpressure, and the fast errors are load-shedding. [The HikariCP wiki's pool sizing page](https://github.com/brettwooldridge/HikariCP/wiki/About-Pool-Sizing) puts it this way: "You want a small pool, saturated with threads waiting for connections."

When the database itself runs out of slots, each engine rejects the next client in its own way. [PostgreSQL documents](https://www.postgresql.org/docs/current/runtime-config-connection.html) that "At most max_connections connections can ever be active simultaneously," and it reports a refusal with [SQLSTATE 53300](https://www.postgresql.org/docs/current/errcodes-appendix.html), `too_many_connections`.

[MySQL's manual](https://dev.mysql.com/doc/refman/8.0/en/too-many-connections.html) says that when clients see Too many connections errors, all available connections are in use by other clients.

MySQL permits max_connections + 1 clients, and the extra connection is reserved for accounts with the CONNECTION_ADMIN or SUPER privilege.

To diagnose an exhausted pool, read the error, find what holds connections, fix that, then resize. Our [guide to an exhausted Postgres pool](https://cogore.com/blog/postgres-connection-pool-exhausted) walks through that order.

## What does one database connection cost?

One database connection costs the server a dedicated process (PostgreSQL) or thread (MySQL) plus working memory that grows with the queries it runs, so no single megabyte figure fits every workload.

[The PostgreSQL manual](https://www.postgresql.org/docs/current/connect-estab.html) says "every client process connects to exactly one backend process", and that the postmaster "spawns a new backend process every time a connection is requested". An idle pooled connection therefore still holds a process.

Query memory adds to that. The [`work_mem` entry](https://www.postgresql.org/docs/current/runtime-config-resource.html) in the runtime-config chapter describes memory for a single sort or hash operation before it writes temporary disk files, and gives a default of four megabytes (4MB).

It also warns that a complex query may run several such operations and that "several running sessions could be doing such operations concurrently".

If each query runs two sort or hash nodes at the default and 100 connections are busy at once, the upper bound for that query shape is:

```text
4 MB x 2 nodes x 100 connections = 800 MB (0.8 GB)
```

A plan with more nodes, or a raised `work_mem`, multiplies it.

MySQL uses threads.

Per-thread buffers follow the query. For [`sort_buffer_size`](https://dev.mysql.com/doc/refman/8.0/en/server-system-variables.html) the manual says "Each session that must perform a sort allocates a buffer of this size", and it lists the default as 262144 bytes.

A pool pays the setup cost once and [reuses the connection](https://cogore.com/learn/connection-reuse). Every pooled connection still costs the database a process or thread, so the pool size sets a memory bill you can bound with this arithmetic.

## How do you apply the database connection pool size formula with Little's Law?

[Little's Law](https://pubsonline.informs.org/doi/10.1287/opre.9.3.383) sets the demand floor: connections in use = borrows per second x hold time in seconds, so 400 borrows/s at 0.025 s each keeps 10 connections in use on average.

The law says the average number of items in a system, L, equals the arrival rate, lambda, times the average time each item spends there, W.

J. D. C. Little proved the formula in "A Proof for the Queuing Formula: L = λ W" (Operations Research, 1961).

Map the symbols to your pool: L is connections in use, lambda is borrows per second, and W is hold time, the seconds between a borrow and the return.

Hold time covers everything that happens while the connection is checked out, including work outside the query.

```text
L = lambda x W
400 borrows/s x 0.025 s = 10 connections in use
```

Now put a 200 ms payment API call inside the transaction. Hold time becomes 0.025 s + 0.200 s = 0.225 s.

```text
400 borrows/s x 0.225 s = 90 connections in use
pool capped at 10: 10 / 0.225 s = about 44 borrows/s
```

The 10-connection pool that served 400 borrows/s now serves about 44. The other requests wait for a free connection.

The result is an average and a floor. Traffic peaks, uneven query times and a utilization target with spare capacity all push the pool above it.

Hold time is the cheapest lever, since halving it halves the floor. Keep transactions short, and do no application work, API calls or page rendering while a connection is held.

Moving the payment call outside the transaction takes this example from 90 connections back to 10.

If the floor is larger than the database can run at once, the database CPU saturates first. A larger [connection pool](https://cogore.com/learn/connection-pooling) then adds queueing inside the database, so cut hold time before you add connections.

Our [pool sizing walkthrough](https://cogore.com/blog/system-design-database-pool-sizing) covers the next steps.

## What does each database connection pool size formula mean?

The two HikariCP formulas answer different questions: cores x 2 plus effective spindle count is a starting point for what the database can run at once, and Tn x (Cm - 1) + 1 is the smallest pool that can't deadlock.

### The database ceiling

[The HikariCP wiki page "About Pool Sizing"](https://github.com/brettwooldridge/HikariCP/wiki/About-Pool-Sizing) writes it as `connections = ((core_count * 2) + effective_spindle_count)` and says it is advocated by the PostgreSQL project.

It says the formula "has held up pretty well across a lot of benchmarks for years". Treat the result as a first guess, then change the pool size and watch throughput and connection wait time.

The wiki defines effective spindle count by cache behavior. It is zero if the active data set is fully cached, and it approaches the real number of spindles as the cache hit rate falls.

The wiki also says nobody has analyzed how well the formula works with SSDs, so its answer on fast storage is open.

### The deadlock minimum

The same wiki has a separate pool-locking section with this formula: `pool size = Tn x (Cm - 1) + 1`. Tn is the maximum number of threads. Cm is the maximum number of simultaneous connections held by a single thread.

With 8 threads that each need 3 connections at once:

```text
Tn x (Cm - 1) + 1 = 8 x (3 - 1) + 1 = 8 x 2 + 1 = 17
```

With a pool of 16, every thread holds 2 connections and waits for a third. None can finish, so none releases anything, and the pool stays locked.

The 17th connection lets one thread get its last connection, finish and release 3, which frees the others in turn. Seventeen is the smallest pool that can't lock, and it sets no throughput target.

A bigger pool only hides the risk, because a larger Tn eventually consumes it. The fix is in the code: stop holding one connection while asking for a second.

The ceiling tells you what the database can run at once, and the Little's Law floor tells you what your traffic needs. Pool-locking is a separate check on the code that borrows connections.

## How many connections can each replica use?

Each process can use its share of the database's connection limit, after you subtract the slots held back for superusers and admin tools and divide what remains across every process that holds a pool at peak scale.

```text
per_process_pool = floor((max_connections - reserved - admin) / (max_replicas_at_surge x workers_per_replica))
```

[The PostgreSQL manual](https://www.postgresql.org/docs/current/runtime-config-connection.html) says `max_connections` "is typically 100 connections" by default, and that `superuser_reserved_connections` defaults to three.

The MySQL Reference Manual gives [151 as the default for `max_connections`](https://dev.mysql.com/doc/refman/8.0/en/server-system-variables.html).

If you set `max_connections` to 200, reserve 3 slots, and keep 7 for admin and monitoring, 190 remain. At a surge of 12 replicas x 4 workers, 48 processes share them.

```text
190 / 48 = 3.96, so 3 connections per process
```

Autoscaling shrinks each share. At 6 replicas the same budget gives 190 / 24 = 7.9, so 7 per process. Size for the surge count, not the quiet one.

### HikariCP settings

In the [HikariCP README](https://github.com/brettwooldridge/HikariCP) settings, set `maximumPoolSize` to the per-process number (default 10).

Leave `minimumIdle` unset, because the README recommends "not setting this value and instead allowing HikariCP to act as a fixed size connection pool."

The two timers have long defaults: `connectionTimeout` defaults to 30000 (30 seconds) and `maxLifetime` to 1800000 (30 minutes).

### PgBouncer settings

The [PgBouncer configuration reference](https://www.pgbouncer.org/config.html) says that in `pool_mode = transaction`, a server connection is assigned to a client only during a transaction.

`default_pool_size` caps server connections per user/database pair, `max_client_conn` caps client connections, and `reserve_pool_size` adds extra connections to a pool.

Many app connections then share fewer database connections, and your budget applies to PgBouncer's server side. Transaction mode supports protocol-level prepared statements when `max_prepared_statements` is above 0.

A pooler adds a network hop and its own limits. Session-level state, such as a `SET` value, doesn't follow a client between transactions.

For the wider method, see our [guide to database pool sizing](https://cogore.com/blog/system-design-database-pool-sizing).

## Which database connection pool size formula wins when limits disagree?

When the three limits disagree, the lower of the database ceiling (B) and the per-process budget (C) wins, and you change the demand floor (A), B or C instead of pushing the pool past it.

| If | What it means | Do this |
| --- | --- | --- |
| A below B and C | Demand fits both limits | Size to A plus headroom, queue the excess briefly in the pool |
| A above B | The database saturates first | Cut hold time, then shed load or queue upstream, then scale the database |
| A above C | The connection budget binds | Add a pooler, or cut replicas or workers |
| A above both | Both limits bind | Cut hold time first, because it lowers A directly |
| B below C | The budget has spare slots | Leave the spare for admin and surge |

```text
pool = at least A with headroom, at most the lower of B and C
when that is impossible: change A, B or C
do not fill the budget just because it is there
```

A pool works as backpressure. When every connection is busy, callers wait in the pool and the application slows down, so the wait never reaches the database.

The smallest pool that meets your p99, error-rate and connection-budget targets is therefore the better design.

Try the cheaper fix first. Shorter transactions come before pool changes, and pool changes come before hardware.

If the load is read-heavy, our [single database vs read replicas](https://cogore.com/vs/single-database-vs-read-replicas) comparison shows when copies add the capacity that a bigger pool can't.

If A still exceeds B after you cut hold time, [a circuit breaker](https://cogore.com/blog/system-design-circuit-breaker-pattern), load-shedding or partitioning handles the rest. Each one keeps excess demand out of the database instead of queueing it there.

## Frequently asked questions

### How many queries can a pool of 10 connections run at once?

A pool of 10 connections runs at most 10 statements at once. If each borrow holds a connection for 50 ms (0.05 s), the pool serves at most 10 / 0.05 = 200 borrows/s. Further requests wait until a connection frees or connectionTimeout expires, which gives you backpressure to monitor.

### Does each read replica get its own connection pool and budget?

Each replica needs its own pool and its own budget, because max_connections is a per-server setting. [PostgreSQL defines it](https://www.postgresql.org/docs/current/runtime-config-connection.html) as the maximum number of concurrent connections to the database server. Divide each server's limit across the processes that connect to it, using the same division as for the primary.

### Do these pool sizing formulas apply outside Java?

Both formulas apply in any language. [Little's 1961 proof](https://pubsonline.informs.org/doi/10.1287/opre.9.3.383) covers the queuing formula L = λW in general, and the budget division uses only server limits and process counts. Setting names differ, so check your driver or pooler documentation.

## Try a saturated system before you size your pool

To apply the database connection pool size formula, pull borrows per second and average hold time from your pool metrics, then compute the floor. Compare it with the database ceiling and with the per-process budget at your surge replica count.

Move external calls out of transactions before you raise `maximumPoolSize` or `default_pool_size`, then change one setting at a time and watch p99 and connection wait time.

To practice reading a system under load first, [play the first level](https://cogore.com/play/signal-01) and run the test. The simulation is deterministic: [the same design always gets the same result](https://cogore.com/about), so you can change one thing and compare runs. Cogore is [free, with no account needed to start](https://cogore.com/).

## Sources

[HikariCP README](https://github.com/brettwooldridge/HikariCP) · [About Pool Sizing, HikariCP wiki](https://github.com/brettwooldridge/HikariCP/wiki/About-Pool-Sizing) · [PostgreSQL documentation: Connections and Authentication](https://www.postgresql.org/docs/current/runtime-config-connection.html) · [MySQL 8.0 Reference Manual: Too many connections](https://dev.mysql.com/doc/refman/8.0/en/too-many-connections.html) · [PostgreSQL Documentation: Connection Establishment](https://www.postgresql.org/docs/current/connect-estab.html) · [PostgreSQL Documentation: Resource Consumption](https://www.postgresql.org/docs/current/runtime-config-resource.html) · [MySQL 8.0 Reference Manual: Server System Variables](https://dev.mysql.com/doc/refman/8.0/en/server-system-variables.html) · [PgBouncer configuration reference](https://www.pgbouncer.org/config.html). Every other source is linked where the article cites it.

Facts checked on 27 December 2026 against 14 sources.
