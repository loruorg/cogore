---
description: Postgres connection pool exhausted? Read the error to see which limit is full, find what holds connections, fix that, then resize. Learn the safe order.
faq:
  - answer: "The pool wait timeout should be set below the caller's own deadline, because a wait longer than that deadline serves no one. If a request must answer in 2 s and its query takes 100 ms, a 500 ms wait leaves room to fail fast. In node-postgres, new requests wait until connectionTimeoutMillis runs out."
    question: What should the pool wait timeout be?
  - answer: "PostgreSQL 9.6 added idle_in_transaction_session_timeout, version 14 added idle_session_timeout, and version 17 added transaction_timeout, according to each release's notes. A server running an older version doesn't recognize a newer setting, so run SHOW server_version before you rely on any of the three on a given server."
    question: Which PostgreSQL version added idle_in_transaction_session_timeout, idle_session_timeout and transaction_timeout?
  - answer: "Alert on three signals: waiting clients above 0, idle in transaction sessions by count and oldest age, and connections used against max_connections. The pool's waiting count tracks queued requests, so it moves first. The other two come from pg_stat_activity and the server limit."
    question: Which alerts catch pool exhaustion early?
image: /blog/postgres-connection-pool-exhausted/featured-16903aa1675d.webp
image_alt: Illustration for Why is your postgres connection pool exhausted?
publishDate: "2026-11-29"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/postgres-connection-pool-exhausted#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1126239\",\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\",\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]}],\"dateModified\":\"2027-01-02\",\"datePublished\":\"2026-11-29\",\"description\":\"Postgres connection pool exhausted? Read the error to see which limit is full, find what holds connections, fix that, then resize. Learn the safe order.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Set the pool wait timeout below the caller's own deadline, because a wait longer than that deadline serves no one. If a request must answer in 2 s and its query takes 100 ms, a 500 ms wait leaves room to fail fast. In node-postgres, new requests wait until connectionTimeoutMillis runs out.\"},\"name\":\"What should the pool wait timeout be?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"PostgreSQL 9.6 added idle_in_transaction_session_timeout, version 14 added idle_session_timeout, and version 17 added transaction_timeout, per each release's notes. An older server doesn't recognize a newer setting, so run SHOW server_version before you rely on one.\"},\"name\":\"Which PostgreSQL version added idle_in_transaction_session_timeout, idle_session_timeout and transaction_timeout?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Alert on three signals: waiting clients above 0, idle in transaction sessions by count and oldest age, and connections used against max_connections. The pool's waiting count tracks queued requests, so it moves first. The other two come from pg_stat_activity and the server limit.\"},\"name\":\"Which alerts catch pool exhaustion early?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q848010\",\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q255063\",\"@type\":\"Thing\",\"description\":\"special user account used for system administration\",\"name\":\"Superuser\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Superuser\",\"https://www.wikidata.org/wiki/Q255063\",\"https://www.google.com/search?kgmid=/m/01n52c\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q756100\",\"@type\":\"Thing\",\"description\":\"JavaScript runtime environment\",\"name\":\"Node.js\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Node.js\",\"https://www.wikidata.org/wiki/Q756100\",\"https://www.google.com/search?kgmid=/m/0bbxf89\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q205663\",\"@type\":\"Thing\",\"description\":\"particular execution of a computer program\",\"name\":\"Process\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Process_(computing)\",\"https://www.wikidata.org/wiki/Q205663\",\"https://www.google.com/search?kgmid=/m/0c909\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\",\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]}],\"name\":\"Why is your postgres connection pool exhausted?\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/SdKwCqCSnWAzyB7twZnE-cjn33N5m8dO.webp\"},\"url\":\"https://cogore.com/blog/postgres-connection-pool-exhausted\"},{\"@id\":\"https://cogore.com/blog/postgres-connection-pool-exhausted#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1126239\"},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL docs: Connections and Authentication\",\"url\":\"https://www.postgresql.org/docs/current/runtime-config-connection.html\"},{\"@type\":\"CreativeWork\",\"name\":\"node-postgres: pg.Pool\",\"url\":\"https://node-postgres.com/apis/pool\"},{\"@type\":\"CreativeWork\",\"name\":\"PgBouncer configuration reference\",\"url\":\"https://www.pgbouncer.org/config.html\"},{\"@type\":\"CreativeWork\",\"name\":\"HikariCP wiki: About Pool Sizing\",\"url\":\"https://github.com/brettwooldridge/HikariCP/wiki/About-Pool-Sizing\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: The Cumulative Statistics System (pg_stat_activity)\",\"url\":\"https://www.postgresql.org/docs/current/monitoring-stats.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Client Connection Defaults\",\"url\":\"https://www.postgresql.org/docs/current/runtime-config-client.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Release 9.6\",\"url\":\"https://www.postgresql.org/docs/release/9.6.0/\"},{\"@type\":\"CreativeWork\",\"name\":\"node-postgres: Pooling\",\"url\":\"https://node-postgres.com/features/pooling\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: System Administration Functions\",\"url\":\"https://www.postgresql.org/docs/current/functions-admin.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Netflix/Hystrix README\",\"url\":\"https://github.com/Netflix/Hystrix\"},{\"@type\":\"CreativeWork\",\"name\":\"PgBouncer changelog\",\"url\":\"https://www.pgbouncer.org/changelog.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL 14 release notes\",\"url\":\"https://www.postgresql.org/docs/release/14.0/\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL 17 release notes\",\"url\":\"https://www.postgresql.org/docs/release/17.0/\"},{\"@type\":\"CreativeWork\",\"name\":\"Cogore: learn system design by playing\",\"url\":\"https://cogore.com/\"}],\"dateModified\":\"2027-01-02\",\"datePublished\":\"2026-11-29\",\"description\":\"Postgres connection pool exhausted? Read the error to see which limit is full, find what holds connections, fix that, then resize. Learn the safe order.\",\"headline\":\"Why is your postgres connection pool exhausted?\",\"image\":\"https://api.birchseek.com/m/SdKwCqCSnWAzyB7twZnE-cjn33N5m8dO.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/postgres-connection-pool-exhausted#webpage\"},\"keywords\":[\"postgres connection pool exhausted\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/postgres-connection-pool-exhausted#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q848010\"},{\"@id\":\"https://www.wikidata.org/wiki/Q255063\"},{\"@id\":\"https://www.wikidata.org/wiki/Q756100\"},{\"@id\":\"https://www.wikidata.org/wiki/Q205663\"},{\"@id\":\"https://www.wikidata.org/wiki/Q165194\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2889},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - postgresql
  - connection pooling
  - pgbouncer
  - node-postgres
  - pg_stat_activity
  - database incidents
title: Why is your postgres connection pool exhausted?
updatedDate: "2027-01-02"
---

**When a postgres connection pool exhausted error appears, first read the error string to learn which of three limits you hit: the application pool, PostgreSQL max_connections, or the pooler. Then group pg_stat_activity by state, find what holds the connections (usually idle in transaction sessions or slow queries), fix that holder, and only then resize the pool from your load.**

If `FATAL: sorry, too many clients already.` is in your logs at 02:47 while checkout sits at p99 9 s, you have a postgres connection pool exhausted incident. The message alone doesn't say which layer is full.

After reading, you can tell which layer is full, check it in an order that is safe mid-incident, and size the pool from your load instead of guessing.

> **Key Takeaways**
> - Connections needed = req/s x seconds held: 200 req/s at 50 ms need 10, while one 2 s query path needs 400.
> - Keep instances x pool size under max_connections minus reserved slots: 20 x 10 overshoots 200 with 3 reserved.
> - PgBouncer transaction pooling leaves leaks and slow queries intact.
> - Timeouts with retries raise arrival rate unless backoff and load shedding cap it.

## Which limit is behind a Postgres connection pool exhausted error?

A postgres connection pool exhausted error comes from one of three limits: the application pool, PostgreSQL's max_connections, or the pooler in front of the database, and the error string names which one.

![Illustration for Which limit is behind a Postgres connection pool exhausted error?](/blog/postgres-connection-pool-exhausted/image-1-6093481cad05.webp)

| Limit | Exact error text | Where you see it | Check first |
| --- | --- | --- | --- |
| PostgreSQL max_connections | FATAL: sorry, too many clients already (SQLSTATE 53300) | Client and server logs | Connection count in pg_stat_activity against max_connections |
| PostgreSQL reserved slots | remaining connection slots are reserved for non-replication superuser connections | Client logs, non-superuser logins | max_connections minus reserved slots |
| Application pool (node-postgres) | Error: timeout exceeded when trying to connect | App logs, 500s while the database looks calm | waitingCount, idleCount, totalCount against max |
| Pooler (PgBouncer) | Described by setting, no string quoted | Pooler log and client errors | max_client_conn and default_pool_size |

Read the error string before you touch any setting, because it names the layer. A hit on PostgreSQL itself reads "FATAL: sorry, too many clients already", the failure when connections exceed max_connections. PostgreSQL's [error codes appendix](https://www.postgresql.org/docs/current/errcodes-appendix.html) files that message under SQLSTATE 53300 (too_many_connections).

The reserved-slots message is the same wall, reached sooner. The [connection settings page](https://www.postgresql.org/docs/current/runtime-config-connection.html) says new connections are accepted only for superusers once active connections reach max_connections minus superuser_reserved_connections.

The cap is hard because each client gets its own server process.

The application pool fails differently. In node-postgres, a request waits for a client until connectionTimeoutMillis runs out. The log line is "Error: timeout exceeded when trying to connect", and the database can sit idle at that moment.

The node-postgres [pool API](https://node-postgres.com/apis/pool) defines waitingCount as "The number of queued requests waiting on a client when all clients are checked out." A rising waitingCount with a calm Postgres points at the app layer.

A pooler adds its own two ceilings. The [PgBouncer config reference](https://www.pgbouncer.org/config.html) describes max_client_conn as the "Maximum number of client connections allowed" and default_pool_size as "How many server connections to allow per user/database pair."

Clients can queue at the pooler while PostgreSQL still has free slots, so it's worth checking both. The [connection pooling concept page](https://cogore.com/learn/connection-pooling) covers why the two sizes differ.

## How many connections does 2,000 req/s need?

Connections needed equal req/s times the seconds each request holds a connection. So 2,000 req/s needs 2,000 times its hold time in seconds. At 200 req/s with 50 ms of hold time, a service needs 10 connections on average.

Past the point where the database is busy, extra connections add queueing instead of throughput. A pool works like a row of checkout counters: each serves one request at a time, and a request that finds them all busy waits in line.

PostgreSQL's [runtime-config docs](https://www.postgresql.org/docs/current/runtime-config-connection.html) say `max_connections` defaults to "typically 100 connections". The same page reserves superuser slots, three by default.

Because PostgreSQL uses a process-per-connection model, each slot is a running backend process.

```text
Illustration (round numbers, not a measurement)

connections needed = req/s x seconds held
  200 req/s x 0.05 s =  10 connections
  200 req/s x 2 s    = 400 connections

fleet check: instances x pool size <= max_connections - superuser_reserved_connections
  20 x 10 = 200 connections
  200 - 3 = 197 slots
  200 > 197, so the last instances get refused
```

Hold time is the lever in most postgres connection pool exhausted incidents. A 2 s hold needs 40 times the connections of a 50 ms hold at the same rate.

An open transaction does the same. If a handler begins a transaction and then waits 2 s on an external API, the connection sits idle in transaction for the whole call.

A 4-core database can't run 400 queries at once. Cut hold time first, with shorter transactions and no external calls inside them, then [size the pool](https://cogore.com/blog/system-design-database-pool-sizing).

The cliff is where arrival rate passes service rate.

A pool of 10 with 50 ms holds serves 10 / 0.05 s = 200 req/s. At 250 req/s, 50 req/s join the queue, so after 60 s about 3,000 requests wait.

Below 200 req/s the queue stays near empty. Above it, the queue never drains.

The [HikariCP wiki page "About Pool Sizing"](https://github.com/brettwooldridge/HikariCP/wiki/About-Pool-Sizing) sizes a pool from the database machine's cores and spindles. It gives the starting formula "connections = ((core_count * 2) + effective_spindle_count)".

If your database server has 4 cores and 1 effective spindle, that gives 9 connections, close to the 10 from the traffic arithmetic. [Connection reuse](https://cogore.com/learn/connection-reuse) is what lets a pool that small carry 200 req/s: connections stay open and pass from one request to the next.

## How do you find transactions that sit idle while holding a connection?

Transactions that sit idle while holding a connection show up in `pg_stat_activity` in the `idle in transaction` state, which [the PostgreSQL statistics documentation](https://www.postgresql.org/docs/current/monitoring-stats.html) defines as "The backend is in a transaction, but is not currently executing a query."

1. Run the diagnostic query.

```sql
SELECT pid, state, xact_start, state_change, wait_event, query
FROM pg_stat_activity
WHERE state = 'idle in transaction'
ORDER BY xact_start ASC;
```

A healthy database returns zero rows, or rows that disappear on the next run. A row with an `xact_start` minutes old is a holder.

The `query` column shows the last statement that session ran, so read it as the last thing the code did before it stalled.

2. Match the statement to code that waits on something outside the database. The usual cause is BEGIN, then an HTTP call to a payment or email provider, then COMMIT. The connection stays checked out for the whole call.

If the provider takes 2 s and 200 req/s take this path, that is 400 connections held. Move the external call outside the transaction, then open a short one to record the result. When it worked, the query no longer lists that statement.

3. Set the safety net. [PostgreSQL's client connection defaults page](https://www.postgresql.org/docs/current/runtime-config-client.html) says `idle_in_transaction_session_timeout` will "Terminate any session that has been idle (that is, waiting for a client query) within an open transaction for longer than the specified amount of time."

The [9.6 release notes](https://www.postgresql.org/docs/release/9.6.0/) list it as new: "Allow sessions to be terminated automatically if they are in idle-in-transaction state for too long".

Try `ALTER ROLE app_user SET idle_in_transaction_session_timeout = '30s';`. New sessions for that role now vanish from the step 1 query after 30 s idle.

4. Handle the error the net creates. The server ends the session, so the client your code checked out gets an error on its next query.

The [node-postgres pooling docs](https://node-postgres.com/features/pooling) state: "You must always return the client to the pool if you successfully check it out, regardless of whether or not there was an error with the queries you ran on the client."

Wrap the work in `try/catch/finally`, call `client.release()` in `finally`, and return a retryable failure to the caller. If you skip the release, the slot stays checked out.

The timeout caps the damage and turns a leak into failed requests. It doesn't find the code path, so a postgres connection pool exhausted error can come back. Keep running step 1 after you set it.

## What is the safe order to fix a Postgres connection pool exhausted incident?

The safe order for a postgres connection pool exhausted incident is to record the error, read the pool counters beside the session states, find the holder, fix it, and resize last.

1. Record the exact error and its time. Copy the string before anything changes.

A node-postgres log line such as `timeout exceeded when trying to connect` names the application pool. `FATAL: sorry, too many clients already` names the server, and its log file sits in `log_directory`, whose [documented default](https://www.postgresql.org/docs/current/runtime-config-logging.html) is `log`.

2. Read the pool counters next to the session states. In node-postgres, log `pool.totalCount`, `pool.idleCount` and `pool.waitingCount` in the same minute as this query:

```sql
SELECT state, count(*)
FROM pg_stat_activity
GROUP BY state
ORDER BY count(*) DESC;
```

- Waiting clients plus many `idle in transaction` sessions: a holder.
- Waiting clients plus many `active` sessions: slow queries or real load.

If the pool is full, log in as an admin: [`superuser_reserved_connections`](https://www.postgresql.org/docs/current/runtime-config-connection.html) keeps slots free for superusers.

3. Find the holder. Sort sessions by the start of their transaction and read `state_change` and `wait_event`:

```sql
SELECT pid, state, xact_start, state_change,
       wait_event_type, wait_event, left(query, 60) AS query
FROM pg_stat_activity
WHERE state <> 'idle'
ORDER BY xact_start NULLS LAST
LIMIT 10;
```

According to the [pg_stat_activity documentation](https://www.postgresql.org/docs/current/monitoring-stats.html), the oldest `xact_start` in state `idle in transaction` is usually the culprit. A long gap since `state_change` means the client stopped talking to the database and never committed.

4. Fix the holder. Add the missing commit, rollback or `client.release()`, or move the external API call out of the transaction.

Use [`pg_terminate_backend(pid)`](https://www.postgresql.org/docs/current/functions-admin.html) on one named session only when you know what it does. It ends the session, and anything it hadn't committed is lost.

For slow queries, [`statement_timeout`](https://www.postgresql.org/docs/current/runtime-config-client.html) aborts any statement that runs past its limit.

5. Resize last. `max_connections` can only be set at server start, so changing it means a restart that drops every session during the incident. A bigger pool before the fix sends more work to a database that is already stuck.

Once the cause is gone, redo the sizing arithmetic from [connection pooling](https://cogore.com/learn/connection-pooling).

Success looks like `waitingCount` back at 0 and `idle in transaction` rows aging out within seconds.

## Why do timeouts and retries turn a slow database into an outage?

A slow database becomes an outage when clients that time out on the pool try again, because each retry adds arrival rate to a part that is already saturated.

Take a pool of 10 connections where each query holds one for 50 ms. It serves 10 / 0.05 s = 200 req/s. At 300 req/s, 100 req/s have nowhere to go.

1. Arrival rate (300 req/s) rises above service rate (200 req/s).
2. The pool queue grows.
3. Waits hit the timeout.
4. Clients retry.
5. Arrival rate rises again, so the queue grows faster.

Four design decisions break that loop, each with its own cost and failure mode:

- A pool wait timeout fails fast and frees callers. Set too short, it drops requests the pool would have served a moment later.
- Retries with exponential backoff and jitter grow the wait after each failure, and random offsets spread clients apart. This smooths the load but still adds traffic.
- [Load shedding rejects work](https://cogore.com/blog/backpressure-vs-load-shedding) above a limit and protects the database. It drops work on purpose, so callers need a defined answer to a rejection.
- A circuit breaker stops calls after repeated failures and ends a retry storm. It needs a half-open probe to learn when to close, and it can trip on noise.

For circuit breakers on the JVM, the [Netflix Hystrix repository README](https://github.com/Netflix/Hystrix) says "Hystrix is no longer in active development, and is currently in maintenance mode." It names Resilience4j as the active project to use instead, so that is the maintained option.

Backpressure, load shedding, circuit breaker and token bucket each have a short page in the [concepts index](https://cogore.com/learn). To watch this failure happen, open the [level map](https://cogore.com/map) and run the Guard world or the Store world on a deterministic simulated board, where the same design gives the same result.

## What does PgBouncer transaction pooling fix, and what does it cost?

PgBouncer in transaction mode lets many client connections share a few server connections. That fixes the multiplication of pools across instances, and it leaves leaks and slow queries exactly where they were.

The [PgBouncer config reference](https://www.pgbouncer.org/config.html) says `pool_mode` takes three values, session, transaction and statement, and that session is the default. In transaction mode, "Server is released back to pool after transaction finishes."

If 20 instances each hold 10 connections, 200 clients can share 25 server connections, because most clients are idle between transactions.

Our [connection pooling concept page](https://cogore.com/learn/connection-pooling) shows the same sharing on a board.

Transaction pooling has four costs:

- Every query crosses one more network link, and you run and monitor one more component.
- Session behavior changes. Protocol-level prepared statements work from [PgBouncer 1.21.0](https://www.pgbouncer.org/changelog.html), through `max_prepared_statements`.
- A leaked client keeps its server connection until its transaction ends. A transaction left open across an external API call holds one for the whole call.
- A query that runs for 2 s occupies a server connection for 2 s, pooled or not.

The `server_lifetime` setting closes a server connection after a maximum age. It recycles connections. It doesn't find a leak.

Add PgBouncer when instances x pool size exceeds `max_connections`. A leak in one code path needs a fix in that code path, and the pooler only moves where the queue forms.

## Bigger pool, more max_connections or PgBouncer: which fix first?

| Fix | What saturates next | Cost to operate | When it breaks |
| --- | --- | --- | --- |
| Bigger application pool | max_connections, then database CPU | One setting, repeated on every instance | Many instances; slow queries only queue inside the database |
| Higher max_connections | Memory and CPU for more backend processes | Restart and headroom planning | Backends are all busy, so more of them add contention |
| PgBouncer transaction mode | Pooler CPU, then the server connection cap | Extra hop, one more service to monitor | Session-level features; leaks and slow queries remain |
| Shorter transactions | Query execution (CPU, I/O) | Code changes and review | The hold is long because the query is slow |
| Caching reads | Cache hit rate, then write load | Invalidation and stale reads | Write-heavy traffic or a low hit rate |
| Read replicas | Primary write load, replication lag | A second database to run | Reads that must see a just-committed write |

Shorter transactions come first for most services, because they lower the connections needed. Take the service from the sizing arithmetic: 200 req/s, each request holding a connection for 2 s, so 400 connections are busy on average. At 50 ms the same load needs 10.

A bigger pool and a higher limit come last for this case. A higher limit can slow the database before the error goes away.

PgBouncer fits many instances whose pools add up past the limit. Add caches and replicas once reads dominate the load on a healthy primary.

Build this case on an empty board in the [Cogore sandbox](https://cogore.com/sandbox) and test each fix with the deterministic simulator.

## Frequently asked questions

### What should the pool wait timeout be?

Set the pool wait timeout below the caller's own deadline, because a wait longer than that deadline serves no one. If a request must answer in 2 s and its query takes 100 ms, a 500 ms wait leaves room to fail fast. In node-postgres, new requests wait until connectionTimeoutMillis runs out.

### Which PostgreSQL version added idle_in_transaction_session_timeout, idle_session_timeout and transaction_timeout?

PostgreSQL [9.6 added idle_in_transaction_session_timeout](https://www.postgresql.org/docs/release/9.6.0/), [version 14 added idle_session_timeout](https://www.postgresql.org/docs/release/14.0/), and [version 17 added transaction_timeout](https://www.postgresql.org/docs/release/17.0/), per each release's notes. An older server doesn't recognize a newer setting, so run SHOW server_version before you rely on one.

### Which alerts catch pool exhaustion early?

Alert on three signals: waiting clients above 0, idle in transaction sessions by count and oldest age, and [connections used against max_connections](https://www.postgresql.org/docs/current/runtime-config-connection.html). The [pool's waiting count](https://node-postgres.com/apis/pool) tracks queued requests, so it moves first. The other two come from pg_stat_activity and the server limit.

## Reproduce the failure on a board, then size the pool

Watch the cliff happen on a board before you run this order on a real system.

Change one part, run it again, and see which part saturates first. [Cogore is free](https://cogore.com/), and you can start without an account.

Then apply the same habit the next time a postgres connection pool exhausted error hits your own service. Before you change any setting:

- Write down the arrival rate and the hold time.
- Check instances x pool size against `max_connections`.
- Look for sessions idle in transaction.

## Sources

[PostgreSQL docs: Connections and Authentication](https://www.postgresql.org/docs/current/runtime-config-connection.html) · [node-postgres: pg.Pool](https://node-postgres.com/apis/pool) · [PgBouncer configuration reference](https://www.pgbouncer.org/config.html) · [HikariCP wiki: About Pool Sizing](https://github.com/brettwooldridge/HikariCP/wiki/About-Pool-Sizing) · [PostgreSQL Documentation: The Cumulative Statistics System…](https://www.postgresql.org/docs/current/monitoring-stats.html) · [PostgreSQL Documentation: Client Connection Defaults](https://www.postgresql.org/docs/current/runtime-config-client.html) · [PostgreSQL Documentation: Release 9.6](https://www.postgresql.org/docs/release/9.6.0/) · [Netflix/Hystrix README](https://github.com/Netflix/Hystrix). Every other source is linked where the article cites it.

Facts checked on 28 November 2026 against 14 sources.
