---
description: "System design database pool sizing: multiply peak queries/s by query time, divide by a utilization target, cap all pools under max_connections. Learn the math."
faq:
  - answer: "A good pool size is peak queries per second times average query time in seconds, divided by a utilization target such as 0.75. Cap the result so every pool in the fleet together stays under the database's connection limit and near its useful concurrency. Check it against measured pool wait time."
    question: What is a good database connection pool size?
  - answer: "The pool size is different from max_connections, because it is only one application's share of the server-wide ceiling for all clients. The shares of every service, instance and autoscaled pod must sum to less than max_connections minus the connections reserved for administrators and tools."
    question: Is the pool size the same as max_connections?
  - answer: "PgBouncer transaction pooling can use prepared statements only when your release has the max_prepared_statements setting and it is non-zero. That setting makes PgBouncer track protocol-level named prepared statements in transaction and statement pooling modes. Check your release's changelog before you rely on it."
    question: Can PgBouncer transaction pooling use prepared statements?
  - answer: "A bigger pool makes a database faster only until it reaches the database's useful concurrency. Past that point, extra connections add contention, so per-query time rises while throughput stays flat. A read replica or a query fix adds capacity, while more connections do not."
    question: Does a bigger pool make a database faster?
image: /blog/system-design-database-pool-sizing/featured-2116991b12bf.webp
image_alt: "Illustration for System design database pool sizing: 3 steps"
publishDate: "2026-11-05"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/system-design-database-pool-sizing#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\",\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]}],\"dateModified\":\"2027-01-02\",\"datePublished\":\"2026-11-05\",\"description\":\"System design database pool sizing: multiply peak queries/s by query time, divide by a utilization target, cap all pools under max_connections. Learn the math.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Start from peak queries per second times average query time in seconds, divided by a utilization target such as 0.75. Cap the fleet total under the database's connection limit, then check it against measured pool wait time.\"},\"name\":\"What is a good database connection pool size?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"The pool size is one application's share of max_connections, which is the server-wide ceiling for all clients. The shares of every service, instance and autoscaled pod must sum to less than max_connections minus the connections reserved for administrators and tools.\"},\"name\":\"Is the pool size the same as max_connections?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Only when your PgBouncer release has the max_prepared_statements setting and it's non-zero, which makes PgBouncer track protocol-level named prepared statements in transaction and statement pooling modes, as the PgBouncer configuration reference describes. Check your release's changelog before you rely on it.\"},\"name\":\"Can PgBouncer transaction pooling use prepared statements?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A bigger pool stops helping once it passes the database's useful concurrency. Extra connections add contention, so per-query time rises while throughput stays flat. Capacity comes from a read replica or a query fix.\"},\"name\":\"Does a bigger pool make a database faster?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1126239\",\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\",\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q848010\",\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]}],\"name\":\"System design database pool sizing: 3 steps\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/ktl2XCdqSyyTzlq8EpNPM4GAwXDgHdpr.webp\"},\"url\":\"https://cogore.com/blog/system-design-database-pool-sizing\"},{\"@id\":\"https://cogore.com/blog/system-design-database-pool-sizing#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q8513\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Connection Establishment\",\"url\":\"https://www.postgresql.org/docs/current/connect-estab.html\"},{\"@type\":\"CreativeWork\",\"name\":\"About Pool Sizing · brettwooldridge/HikariCP Wiki\",\"url\":\"https://github.com/brettwooldridge/HikariCP/wiki/About-Pool-Sizing\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Connections and Authentication\",\"url\":\"https://www.postgresql.org/docs/current/runtime-config-connection.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Quotas and constraints for Amazon RDS\",\"url\":\"https://docs.aws.amazon.com/AmazonRDS/latest/UserGuide/CHAP_Limits.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Client Connection Defaults\",\"url\":\"https://www.postgresql.org/docs/current/runtime-config-client.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PgBouncer configuration\",\"url\":\"https://www.pgbouncer.org/config.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PgBouncer features\",\"url\":\"https://www.pgbouncer.org/features.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PgBouncer changelog\",\"url\":\"https://www.pgbouncer.org/changelog.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Monitoring Database Activity (pg_stat_activity)\",\"url\":\"https://www.postgresql.org/docs/current/monitoring-stats.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Cogore Level 1 (Signal world)\",\"url\":\"https://cogore.com/play/signal-01\"}],\"dateModified\":\"2027-01-02\",\"datePublished\":\"2026-11-05\",\"description\":\"System design database pool sizing: multiply peak queries/s by query time, divide by a utilization target, cap all pools under max_connections. Learn the math.\",\"headline\":\"System design database pool sizing: 3 steps\",\"image\":\"https://api.birchseek.com/m/ktl2XCdqSyyTzlq8EpNPM4GAwXDgHdpr.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/system-design-database-pool-sizing#webpage\"},\"keywords\":[\"system design database pool sizing\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/system-design-database-pool-sizing#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1126239\"},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\"},{\"@id\":\"https://www.wikidata.org/wiki/Q848010\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2982},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"scheduling algorithm for network transmissions\",\"name\":\"Token bucket\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Token_bucket\",\"https://www.wikidata.org/wiki/Q386456\",\"https://www.google.com/search?kgmid=/m/046lg1\"]},{\"@type\":\"Thing\",\"description\":\"force opposing the flow of fluid through pipes\",\"name\":\"Back pressure\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Back_pressure\",\"https://www.wikidata.org/wiki/Q320170\",\"https://www.google.com/search?kgmid=/m/09x4fb\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"name\":\"Reactive Streams\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Reactive_Streams\",\"https://www.wikidata.org/wiki/Q22342969\",\"https://www.google.com/search?kgmid=/g/11bxfgp2j9\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"rate-seeking algorithm\",\"name\":\"Exponential backoff\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Exponential_backoff\",\"https://www.wikidata.org/wiki/Q1417920\"]},{\"@type\":\"Thing\",\"description\":\"management of data rate\",\"name\":\"Flow control\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Flow_control_(data)\",\"https://www.wikidata.org/wiki/Q612457\",\"https://www.google.com/search?kgmid=/m/05h69h\"]},{\"@type\":\"Thing\",\"description\":\"cross-platform binary RPC protocol\",\"name\":\"GRPC\",\"sameAs\":[\"https://en.wikipedia.org/wiki/GRPC\",\"https://www.wikidata.org/wiki/Q26356541\",\"https://www.google.com/search?kgmid=/g/11cp5mklv8\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"means of interprocess communication in software engineering\",\"name\":\"Message queue\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Message_queue\",\"https://www.wikidata.org/wiki/Q1065525\",\"https://www.google.com/search?kgmid=/m/027jdt\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"clock deviation from perfect periodicity\",\"name\":\"Jitter\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Jitter\",\"https://www.wikidata.org/wiki/Q1052698\",\"https://www.google.com/search?kgmid=/m/0bb8g\"]},{\"@type\":\"Thing\",\"description\":\"a validation process for connections in communication systems\",\"name\":\"Admission control\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Admission_control\",\"https://www.wikidata.org/wiki/Q4683813\",\"https://www.google.com/search?kgmid=/g/1224mzx8\"]},{\"@type\":\"Thing\",\"description\":\"American video-sharing platform owned by Alphabet Inc.\",\"name\":\"YouTube\",\"sameAs\":[\"https://en.wikipedia.org/wiki/YouTube\",\"https://www.wikidata.org/wiki/Q866\",\"https://www.google.com/search?kgmid=/m/09jcvs\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - system design
  - connection pooling
  - postgresql
  - pgbouncer
  - autoscaling
title: "System design database pool sizing: 3 steps"
updatedDate: "2027-01-02"
---

**System design database pool sizing works in three steps. Multiply peak queries/s by query time in seconds to get connections in flight (Little's Law), then divide by a utilization target to leave headroom. Cap the sum of every pool in every service and autoscaled pod under the database's connection limit and near its core count, and let pool wait time tell you when to resize.**

System design database pool sizing lands on engineers who run a production service and on candidates at an interview whiteboard. Both need a number they can defend.

After reading, you'll be able to compute a pool size from load, split it across an autoscaled fleet, and read the metrics that say when to move it.

> **Key Takeaways**
> - Divide the fleet's connection budget by the maximum pod count: 12 pods x 10 = 120 already exceeds 97 usable slots.
> - The (core_count * 2) + effective_spindle_count formula uses the database server's cores and is a starting point.
> - Check your PgBouncer version before relying on protocol-level prepared statements in transaction pooling.
> - Keep the acquire timeout below the request timeout, since retries multiply demand on a full pool.

## What is database pool sizing in system design?

System design database pool sizing is choosing how many connections an application keeps open to the database. The pool caps concurrent queries and holds waiting requests in a queue.

![Illustration for What is database pool sizing in system design?](/blog/system-design-database-pool-sizing/image-1-3a67696f215f.webp)

That size decides where overload shows up: as wait time in the application or as contention inside the database.

Pools exist because each connection costs the server real work. [PostgreSQL's connection documentation](https://www.postgresql.org/docs/current/connect-estab.html) says the server uses a supervisor process that "spawns a new backend process every time a connection is requested", so every open connection is a server process.

Assume an 8 vCPU primary that answers 2,000 queries/s at 16 concurrent queries and takes 1,500 queries/s at peak.

```text
capacity:  16 concurrent / 0.008 s = 2,000 queries/s
demand:    1,500 queries/s at peak
in flight: 1,500 x 0.008 s = 12 connections
```

Demand sits below capacity, so the pool cap decides where any queue forms. With the pool capped near 16, extra requests wait in the application. With no cap, they all reach the database and compete for 8 vCPU.

On a Cogore board, a queue part in front of a database part models the same effect, and busy parts glow hot and slow down. [Level 1](https://cogore.com/play/signal-01) puts an overloaded database on the board.

## How does system design database pool sizing work from load?

You [size a database connection pool from load](https://cogore.com/blog/database-connection-pool-size-formula) by multiplying peak queries per second by mean query time, then dividing by the utilization you want the pool to run at.

The steps below apply that method to one scenario.

Every input in the steps is an assumed figure.

1. Measure peak queries/s and mean service time under load. Read the mean from the database during a peak or a load test, because an idle database answers faster. The scenario assumes 1,500 queries/s and an 8 ms mean.
2. Multiply to get connections in flight. Convert milliseconds to seconds first, since skipping that conversion is the usual arithmetic slip.
3. Divide by a utilization target. A pool that runs at 100% has no room for bursts, so the queue grows at every spike. This scenario assumes a 75% target.

```text
L = 1,500 queries/s x 0.008 s = 12 connections in flight
12 / 0.75 = 16 connections for the whole fleet
```

4. Run a stress check with a slower mean. If slow queries double the mean time to 16 ms, the same load gives 1,500 x 0.016 = 24 in flight. That's above 16, so the pool saturates and requests wait.
5. Record the result as the fleet-wide total. Sixteen connections is the sum across every pod, service and worker, and each pod's share comes from splitting that total across the pods that connect to the database.

Put p99 query time in the stress check and in your timeout settings. Sizing the steady state from p99 would inflate the pool for a case that only a small share of queries hit.

A flat 2x multiplier on the 12 in-flight connections gives 24, which quietly assumes the pool runs at 50% utilization. Dividing by a stated utilization target makes that choice explicit, and you can change it on purpose.

At the measured peak, a well-sized pool shows active connections averaging near 12 of 16 while the pool-wait metric stays near zero.

If active connections sit at 16 for minutes, either the load or the mean query time moved. Repeat steps 1 to 3 with the new inputs.

## Why can a bigger database pool make queries slower?

A bigger database pool can make queries slower because the database runs only as many queries at once as it has CPU cores, and every connection past that point adds waiting instead of work.

The [HikariCP wiki page "About Pool Sizing"](https://github.com/brettwooldridge/HikariCP/wiki/About-Pool-Sizing) gives a starting formula: "connections = ((core_count * 2) + effective_spindle_count)". The wiki says "This formula is advocated by the PostgreSQL project".

It also warns that "There hasn't been any analysis so far regarding how well the formula works with SSDs." Treat the spindle term as unclear on flash storage, and treat the whole result as a value to test.

The cores in that formula belong to the database server. An app host with 64 cores in front of an 8 vCPU database still gets a starting value near 16, because the database does the work.

Here's what happens to query time past that point.

```text
Assumption: 8 vCPU database, saturates at 2,000 queries/s

16 connections: 16 / 2,000 = 0.008 s = 8 ms per query
97 connections: throughput stays 2,000 queries/s
                97 / 2,000 = 0.0485 s = 48.5 ms per query
```

Throughput stays at 2,000 queries/s, and each query now takes 48.5 ms instead of 8 ms. The extra 81 connections only lengthen the line inside the database.

CPU cores saturate first. Once every core is busy, a new query waits for a core, and the scheduler switches between more processes.

Memory comes next. The [PostgreSQL documentation on how connections are established](https://www.postgresql.org/docs/current/connect-estab.html) says it implements a "process per user" client/server model in which "every client process connects to exactly one backend process". Each idle or busy connection therefore costs a whole operating system process.

Lock contention is the third limit. More concurrent transactions mean more chances to wait on the same rows.

## How big can each pool be when pods autoscale?

Each pod's pool can be the fleet's connection budget divided by the maximum pod count, so that every pool in every pod, service and job fits under the database's connection limit and under the concurrency it can use.

The [PostgreSQL connection settings](https://www.postgresql.org/docs/current/runtime-config-connection.html) define max_connections as "the maximum number of concurrent connections to the database server". They also say that once active connections reach max_connections minus superuser_reserved_connections, "new connections will be accepted only for superusers".

Assume the 8 vCPU primary runs max_connections at 100 with 3 reserved slots, so 97 are usable. At 02:47 a deploy lets the autoscaler grow the fleet from 4 pods to 12. Each pod keeps its pool of 10, so 120 connections chase 97 slots and the database refuses the rest.

The starting 40 were already 24 above the 16 connections an 8 vCPU database can use well (8 cores x 2).

| Fleet | Pods x pool size | Connections | Result |
| --- | --- | --- | --- |
| Before the deploy | 4 x 10 | 40 | Under 97 usable, far above the 16 the database uses well |
| After the deploy | 12 x 10 | 120 | Above 97 usable, new connections refused |
| Autoscaler capped | 8 x 2 | 16 | Fits both limits |

```text
per-pod pool = fleet connection budget / maximum pod count

budget = usable connections - other services - jobs - admin reserve
16 / 8 pods = 2 connections per pod
```

Count every service and job that shares the database, and keep slots free for admin tools.

The 4 x 10 fleet fits only until the autoscaler adds pods. The 12 x 10 fleet exceeds the usable limit outright.

The 8 x 2 fleet suits a database with a fixed budget and an autoscaler ceiling that matches it. Backpressure then forms in the app queue, where [load shedding](https://cogore.com/learn) can act on it.

Managed databases set the ceiling from memory. [Amazon RDS quotas documentation](https://docs.aws.amazon.com/AmazonRDS/latest/UserGuide/CHAP_Limits.html) says the number of simultaneous connections "varies by DB engine type and the memory allocation of the DB instance class".

For RDS for PostgreSQL the parameter group derives max_connections from the formula `LEAST({DBInstanceClassMemory/9531392}, 5000)`. Resize the instance and the ceiling moves, so recompute the per-pod pool afterward.

Idle connections also eat the budget. [PostgreSQL's client connection defaults](https://www.postgresql.org/docs/current/runtime-config-client.html) say `idle_session_timeout` will "Terminate any session that has been idle (that is, waiting for a client query), but not within an open transaction, for longer than the specified amount of time."

On the connection settings page, tcp_keepalives_idle only sets when the operating system sends a keepalive probe, and it closes nothing. Keep the pool's maxLifetime shorter than any server or network-side close, so the pool retires a connection before something else kills it.

## What happens when the connection pool is full?

When a [connection pool is full](https://cogore.com/blog/postgres-connection-pool-exhausted), each new request waits in a queue until a connection frees up or a timer gives up on it.

Assume a pool of 16 connections where each query holds a connection for 16 ms, while 1,500 queries/s arrive.

```text
pool throughput = 16 / 0.016 s = 1,000 queries/s
arrivals        = 1,500 queries/s
queue growth    = 1,500 - 1,000 = 500 requests/s
```

The queue gains 500 waiting requests every second. Each query still takes 16 ms once it holds a connection, so the added delay is the line in front of the database.

Two timers decide what callers see. The **acquire timeout** limits how long a request waits for a connection, and the **request timeout** limits the whole call.

Set the acquire timeout well below the request timeout. A request then fails fast with a clear error instead of waiting in line past its own deadline.

Retries make the queue worse. If clients retry each failure 2 more times, 1,500 attempts/s become up to 4,500 attempts/s against 1,000 of capacity.

Three controls stop the spiral:

- Backpressure tells callers to slow down when the pool can't keep up, so the queue stops growing.
- Load shedding rejects some requests at once, such as low-priority ones, so the rest finish before their deadlines.
- A circuit breaker stops calls to a failing dependency for a short period, so retries stop piling onto it.

The database can guard itself too. The [PostgreSQL client connection docs](https://www.postgresql.org/docs/current/runtime-config-client.html) say `statement_timeout` will "Abort any statement that takes more than the specified amount of time." Together with `idle_session_timeout`, it releases connections that slow or forgotten sessions would otherwise hold.

You can build a queue part in front of a database part in the [free sandbox](https://cogore.com/sandbox). Cogore's [system design concept pages](https://cogore.com/learn) define backpressure, load shedding and circuit breakers in more detail.

## PgBouncer, read replica or query fix: which do you need?

The remedy depends on what saturates: PgBouncer fixes too many client connections, a read replica fixes read load, and a query fix fixes slow queries.

| Remedy | What saturates | Failure behavior | Cost |
| --- | --- | --- | --- |
| App-level pool only | Server connection slots as pods multiply | New connections refused at the limit | Configuration only |
| PgBouncer in front | Client connection limit, then the small server pool | Clients queue for a server connection | One more part to run, one extra hop |
| Read replica | Primary CPU from reads | Stale reads under replication lag | An extra machine, plus read routing |
| Query fix | Database CPU or I/O per query | Slow queries stay slow until fixed | Engineering time |

The [PgBouncer configuration docs](https://www.pgbouncer.org/config.html) name three `pool_mode` values: session, transaction and statement. In transaction mode, "Server is released back to pool after transaction finishes." That lets many clients share few server connections.

Two settings set the shape. `default_pool_size` is described as "How many server connections to allow per user/database pair," and `max_client_conn` as "Maximum number of client connections allowed."

In the autoscaling scenario, 12 pods x 10 = 120 client connections can map onto a 16-connection server pool, well under the 97 usable slots.

A pooler adds a hop and one more part to run, and slow queries stay slow behind it. A query fix lowers service time, which lowers L in L = λ x W: at 1,500 queries/s, an 8 ms query holds 12 connections in flight, and a 4 ms query holds 6.

Transaction pooling breaks features that need session state. The [PgBouncer features page](https://www.pgbouncer.org/features.html) lists `SET/RESET`, `LISTEN` and session-level advisory locks among them. A client that sets a session variable in one transaction may land on a different server connection in the next.

Prepared statements depend on the release. The [PgBouncer changelog](https://www.pgbouncer.org/changelog.html) for 1.21.0 says "Add support for protocol-level named prepared statements!", controlled by `max_prepared_statements`. Releases before that one can't use them in transaction pooling.

- App-level pool only: best for a small, fixed fleet whose pools sum under the database limit.
- PgBouncer in front: best for many client connections or pod churn, when queries are already fast and the app uses no session state.
- Read replica: best for read-heavy load where slightly stale reads are acceptable.
- Query fix: best when service time is the cause, which a pooler or replica can't change.

## Which metrics drive system design database pool sizing?

Four pool metrics tell you when to resize: wait time to acquire, waiting count, active versus idle connections, and acquire-timeout rate.

The alert thresholds here come from this scenario's targets (75% utilization, an acquire timeout shorter than the request timeout). Look up the exact metric names in your pool library's documentation before you build dashboards.

1. **Wait time to acquire** shows how long a request sits before it gets a connection. Alert when p99 wait exceeds 10% of the request latency target, because past that point the queue eats the budget the query needs.
2. **Waiting count** shows how many requests are queued right now. Alert when it stays above 0 for a sustained period, such as 5 minutes. A brief blip is normal, and a standing queue means demand exceeds the pool.
3. **Active versus idle** shows how many connections are running a query. Alert when active divided by pool size stays above 0.75, which for a pool of 16 means more than 12 active.
4. **Timeout rate** counts requests that gave up waiting for a connection. Page on any sustained acquire-timeout rate above 0, since each one is a failed request and client retries add demand to a full pool.

If active connections look high while the database is quiet, check the `state` column of `pg_stat_activity`. [PostgreSQL's monitoring docs](https://www.postgresql.org/docs/current/monitoring-stats.html) define `idle in transaction` as "The backend is in a transaction, but is not currently executing a query." Those sessions hold a connection and do no work.

Read wait time next to database CPU. High wait with low database CPU means the pool is the limit, so raise it, as long as pool size times maximum pod count stays under the 97 usable connections.

High wait with high database CPU means the database is the limit, and a bigger pool only moves the queue inside it. Leave the pool alone and fix the slow queries, add a read replica, or shed load.

## Frequently asked questions

### What is a good database connection pool size?

Start from peak queries per second times average query time in seconds, divided by a utilization target such as 0.75. Cap the fleet total under the database's connection limit, then check it against measured pool wait time.

### Is the pool size the same as max_connections?

The pool size is one application's share of max_connections, which is the server-wide ceiling for all clients. The shares of every service, instance and autoscaled pod must sum to less than max_connections minus the connections reserved for administrators and tools.

### Can PgBouncer transaction pooling use prepared statements?

Only when your PgBouncer release has the max_prepared_statements setting and it's non-zero, which makes PgBouncer track protocol-level named prepared statements in transaction and statement pooling modes, as the [PgBouncer configuration reference](https://www.pgbouncer.org/config.html) describes. Check your release's changelog before you rely on it.

### Does a bigger pool make a database faster?

A bigger pool stops helping once it passes the database's useful concurrency. Extra connections add contention, so per-query time rises while throughput stays flat. Capacity comes from a read replica or a query fix.

## What should you do about system design database pool sizing this week?

Today, compute L = λ × W from your own measured peak queries/s and mean query time, then divide by your utilization target.

This week, list every service and job that connects to the database and set the fleet budget. Divide it by the autoscaler's maximum pod count, cap the autoscaler there, and set the acquire timeout below the request timeout so a full pool fails fast.

This month, add the four pool metrics to your dashboards, then decide whether many client connections or pod churn justify a pooler.

To see capacity and cost play out on a board, [play level 1](https://cogore.com/play/signal-01), a first-server level in the Signal world where busy parts glow hot and slow down. The [level map](https://cogore.com/map) shows the levels after it.

## Sources

[PostgreSQL Documentation: Connection Establishment](https://www.postgresql.org/docs/current/connect-estab.html) · [Cogore Level 1 (Signal world)](https://cogore.com/play/signal-01) · [About Pool Sizing · brettwooldridge/HikariCP Wiki](https://github.com/brettwooldridge/HikariCP/wiki/About-Pool-Sizing) · [PostgreSQL Documentation: Connections and Authentication](https://www.postgresql.org/docs/current/runtime-config-connection.html) · [Quotas and constraints for Amazon RDS](https://docs.aws.amazon.com/AmazonRDS/latest/UserGuide/CHAP_Limits.html) · [PostgreSQL Documentation: Client Connection Defaults](https://www.postgresql.org/docs/current/runtime-config-client.html) · [PgBouncer configuration](https://www.pgbouncer.org/config.html) · [PgBouncer features](https://www.pgbouncer.org/features.html). Every other source is linked where the article cites it.
