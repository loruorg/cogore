# Levels and parts

The tests of this crate compare the content with these tables.

## Appendix A. Level catalog (306 levels)

### A.0 Core path (41 levels, about 2 hours)

The only gated route. One idea per level, mixed types, a boss at the end of each chapter. Each boss tests 2 new ideas and 1 older one; a failed boss links to the level that taught the missing idea. Difficulty rises from d1 to d4 across the path; bosses sit one step higher than their chapter.

| # | Chapter | Id | Title | Type | Concept | Min |
|---|---|---|---|---|---|---|
| 1 | 1 One machine | signal-01 | Overloaded database | Build | find the bottleneck | 1 |
| 2 | 1 | signal-03 | Latency ladder | Order | ns, µs, ms magnitudes | 1 |
| 3 | 1 | metal-01 | Fifty dependent reads | Estimate | the slow tier sets the time | 2 |
| 4 | 1 | signal-02 | Two boxes | Build | a box is a limit and a failure domain | 3 |
| 5 | 1 | signal-05 | How many boxes? | Estimate | QPS x CPU time / usable cores | 1.5 |
| 6 | 1 | signal-11 | Safe load limit | Tune | utilization knee, headroom | 2 |
| 7 | 1 boss | signal-20 | Black Friday | Survive | capacity planning | 5 |
| 8 | 2 Caching | cache-02 | Hit ratio | Tune | working set, popularity | 2.5 |
| 9 | 2 | cache-03 | TTL and stale reads | Tune | freshness trade-off | 2 |
| 10 | 2 | cache-04 | Stampede | Fix | thundering herd, coalescing | 3 |
| 11 | 2 | cache-07 | Images at the edge | Build | CDN, origin egress | 3 |
| 12 | 2 boss | cache-20 | Flash crowd | Survive | edge plus origin protection | 5 |
| 13 | 3 Many machines | signal-08 | One big or three small | Choose | scale up vs scale out | 1 |
| 14 | 3 | scale-01 | Behind the balancer | Build | load balancing, health checks | 3 |
| 15 | 3 | signal-15 | Stateless | Build | state outside the process | 3 |
| 16 | 3 boss | boss-shortener | URL shortener | Build, 3 stages | ids, 100:1 reads, survive a box loss | 6 |
| 17 | 4 Queues | queue-01 | Queue the email | Build | async work | 3 |
| 18 | 4 | signal-09 | Requests in flight | Estimate | Little's law | 1 |
| 19 | 4 | queue-11 | Backpressure | Build | bounded queue, reject early | 3 |
| 20 | 4 | queue-04 | Duplicate delivery | Fix | at-least-once, idempotency key | 3 |
| 21 | 4 boss | queue-20 | Event storm | Survive | consumer lag, partitions | 5 |
| 22 | 5 Failure | guard-01 | Timeouts | Tune | deadline budget, caller slots | 2 |
| 23 | 5 | queue-19 | Retry storm | Fix | backoff, jitter, retry budget | 3 |
| 24 | 5 | guard-17 | Count the nines | Estimate | serial availability | 1.5 |
| 25 | 5 | metal-11 | Spread across racks | Build | rack and power failure domains | 4 |
| 26 | 5 boss | guard-20 | Multi-cause incident | Fix, 3 edits | timeout, retry amplification, breaker | 5 |
| 27 | 6 Copies | store-07 | Read replicas | Build | replication lag | 3 |
| 28 | 6 | store-08 | Read your own writes | Fix | session guarantee | 2 |
| 29 | 6 | quorum-01 | Sync or async copy | Build | ack mode, lost writes | 3 |
| 30 | 6 | quorum-04 | Cut the network | Build | partition, majority | 3 |
| 31 | 6 | quorum-08 | Quorum sizes | Tune | quorum overlap | 2 |
| 32 | 6 boss | quorum-28 | Partition storm | Survive | correctness under partitions | 5 |
| 33 | 7 Partitions | scale-08 | Shard key | Choose | hot shard cost | 1 |
| 34 | 7 | scale-10 | Add a node | Build | consistent hashing | 3 |
| 35 | 7 | scale-15 | Tail at scale | Estimate | fan-out tail latency | 1 |
| 36 | 7 | fabric-03 | Split the model | Choose | HBM size, NVLink vs network vs PCIe | 2 |
| 37 | 7 boss | boss-likes | Likes at scale | Build, 3 stages | shard key, hot key, add a node | 5 |
| 38 | 8 Planet | light-01 | Light in glass | Estimate | glass at 0.68 c vs air and vacuum | 1.5 |
| 39 | 8 | light-02 | Rank long paths | Order | medium, distance, altitude | 1 |
| 40 | 8 | light-07 | Where space wins | Tune | crossover distance for laser links | 2 |
| 41 | 8 boss | boss-continents | Three continents | Build, 3 stages | GeoDNS, regional reads, laser vs fiber | 6 |

Boss stages:
- `boss-shortener`: stages 1 to 3 of challenge 23 (create and redirect, ids without collisions, 100:1 read cache); one box fails at 0:30 in stage 3.
- `boss-likes`: s1 choose a shard key for posts; s2 a celebrity post makes a hot key, so split the counter; s3 add a node and move under 30 percent of keys.
- `boss-continents`: s1 GeoDNS to the nearest of 3 regions; s2 regional read replicas, p99 under 120 ms per region; s3 London to Singapore replication lag under 50 ms: subsea fiber (about 69 ms) fails, a low-orbit laser link (about 43 ms) passes but costs more per GB and has less bandwidth, so only hot data goes over it.

Unlocks (`path.json`): chapter 1 opens Signal and Metal; 2 opens Cache; 3 opens Scale and Wire; 4 opens Queue, Flow, Lock and Chain; 5 opens Guard and Watch; 6 opens Store and Quorum; 7 opens Fabric, Model and Agent; 8 opens Light and Pixel. After the core path, everything is open. Depth worlds start at d2 and mark core levels as "done in core".

Review inside the path: every concept comes back 1 to 3 chapters later (latency magnitudes at 36 and 38 to 40; capacity math at 7, 18, 21, 26; caching at 16, 27, 37; failure domains at 25, 30, 32, 41; replication at 32, 37, 41; partitioning at 37, 41).

### A.1 Signal: first server, latency, bandwidth, capacity, cost (19)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| signal-01 | Overloaded database | Build | cache, read load | One box runs app and DB; reads overload it. Add a cache. p99 under 200 ms. |
| signal-02 | Two boxes | Build | separation of concerns, capacity | 2 x (2 vCPU, 8 GB). Split app and DB across boxes. Pass the target load. |
| signal-03 | The latency ladder | Order | latency numbers | Order 8 operations from fastest to slowest (cache hit to cross-ocean round trip). |
| signal-05 | How many boxes? | Estimate | QPS, utilization | Given peak QPS and per-request CPU, how many 2 vCPU boxes at 60 percent use? |
| signal-06 | The 1 Gbps pipe | Build | bandwidth, NIC limits | Large images saturate the NIC. Move them to object storage. Errors under 0.1 percent. |
| signal-07 | The egress bill | Estimate | bandwidth cost | 1M users download 2 MB a day. Monthly egress in TB and cost. |
| signal-08 | One big or three small | Choose | vertical vs horizontal | One big box or three small ones? A box failure at 0:40 shows the answer. |
| signal-09 | Requests in flight | Estimate | concurrency | 2,000 req/s at 150 ms each. How many requests are in flight? |
| signal-10 | Worker pool size | Tune | worker pools, memory | Set the worker pool: too few queue, too many run out of RAM. |
| signal-11 | Safe load limit | Tune | utilization, queueing | Raise load until p99 breaks. Set the max safe load with 30 percent headroom. |
| signal-12 | Cold start | Fix | serverless cold starts | Functions miss p99 after idle time. Fix with a warm pool within budget. |
| signal-13 | Disk full | Fix | storage growth, logs | Logs fill the disk at 0:50. Rotate and ship logs; the app must not stop. |
| signal-14 | A year of writes | Estimate | storage sizing | 5M writes a day at 2 KB with 3 copies. Storage after one year. |
| signal-15 | Stateless | Build | sessions, load balancing | Sessions on one box break on failure. Move sessions out; survive a box loss. |
| signal-16 | Too many connections | Fix | DB connection limits, pooling | 12 app replicas exhaust DB connections. Add a pooler; errors to zero. |
| signal-17 | Shared CPU | Tune | noisy neighbors, headroom | Shared vCPU steal spikes. Choose headroom or dedicated cores within budget. |
| signal-18 | Static first | Build | static hosting, object storage | Edge-only limit. Serve a docs site with no origin server. |
| signal-19 | 512 MB | Build | efficiency, embedded DB | One box with 1 vCPU, 512 MB. Serve a read-heavy blog under 100 ms p99. |
| signal-20 | Black Friday | Survive | capacity planning | Five traffic waves on two boxes plus wave budget. Keep SLO 95 percent of the time. |

### A.2 Wire: networking and protocols (21)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| wire-01 | After you press Enter | Order | request lifecycle | Order DNS, TCP, TLS, request, server work, response, render. |
| wire-02 | Connection reuse | Choose | connection reuse, RTT | New connection per request or keep-alive, on a 90 ms mobile link. |
| wire-04 | HTTP/2 multiplexing | Fix | HTTP/1.1 limits, multiplexing | 120 small assets crawl over 6 connections. Fix with HTTP/2. |
| wire-05 | HTTP/3 on a lossy link | Choose | head-of-line blocking, QUIC | HTTP/2 or HTTP/3 on a link with 2 percent loss. |
| wire-06 | TLS 1.3 handshake | Order | TLS 1.3 | Order the steps of a TLS 1.3 handshake. |
| wire-07 | Zero round trips | Choose | 0-RTT, replay | Use 0-RTT for repeat visits, but which requests are safe to replay? |
| wire-08 | Time to live | Tune | DNS TTL, failover | Set TTL: fast failover vs resolver load and cost. |
| wire-09 | Closest region | Build | GeoDNS, latency | Users on 3 continents. Route each to the nearest region; p99 per region. |
| wire-10 | One address, everywhere | Choose | anycast vs GeoDNS | Pick the edge routing for a global API with fast failover. |
| wire-11 | REST or gRPC | Choose | serialization, internal APIs | A service mesh burns CPU on JSON. Pick the protocol and see CPU drop. |
| wire-12 | Compression level | Tune | compression, payload size | Compression level vs CPU vs bandwidth on a 1 Gbps link. |
| wire-13 | Polling storm | Fix | polling, push | 100k clients poll every 2 s. Replace with push; cut load 90 percent. |
| wire-14 | One-way news | Choose | SSE vs WebSocket | Server-to-client updates only. Pick the simplest transport. |
| wire-15 | A million sockets | Estimate | connection memory | RAM for 1M WebSockets at 20 KB each; boxes needed. |
| wire-16 | Live scores | Build | fan-out, pub/sub | Push goal updates to 200k viewers within 1 s. |
| wire-17 | Webhooks that land | Build | retries, signing, DLQ | Deliver to flaky receivers: retries with backoff, signatures, dead letters. |
| wire-18 | The long fat pipe | Estimate | bandwidth-delay product | 1 Gbps at 100 ms RTT. Window size needed for full speed. |
| wire-20 | L4 or L7 | Choose | load balancer layers | Route by path and terminate TLS, or pass through? |
| wire-21 | Loss across the ocean | Fix | loss, congestion control | Cross-region transfer collapses under loss. Change protocol or settings. |
| wire-22 | N+1 at the gateway | Fix | GraphQL, batching | A resolver calls a service 50 times per query. Batch the calls. |
| wire-26 | 200k devices | Build | MQTT, QoS | IoT fleet with flaky links. Brokers, QoS 1, retained messages; no lost commands. |

### A.3 Cache: caches, CDNs, edge (16)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| cache-02 | Hit ratio | Tune | working set, Zipf | Size the cache to reach a 90 percent hit ratio at minimum cost. |
| cache-03 | TTL and stale reads | Tune | TTL, staleness | TTL vs stale reads: stale reads under 1 percent, hit ratio over 80 percent. |
| cache-04 | Stampede | Fix | thundering herd | A hot key expires and the DB falls over. Coalesce requests or refresh early. |
| cache-05 | Write-through or write-back | Choose | write policies | Lower latency or no data loss on a cache crash? |
| cache-06 | Invalidate | Build | invalidation | Prices must update within 1 s across 4 app replicas with local caches. |
| cache-07 | Images at the edge | Build | CDN | Move image egress to a CDN; cut origin egress 90 percent. |
| cache-08 | Origin shield | Tune | CDN tiers | 40 edge locations miss at once. Add a shield; origin load under target. |
| cache-09 | The cache key | Fix | cache keys | Tracking params in the key give a 3 percent hit ratio. Normalize the key. |
| cache-10 | LRU or LFU | Choose | LRU vs LFU | A nightly scan flushes the cache. Pick the eviction policy. |
| cache-11 | The hot key | Fix | hot keys | One celebrity profile melts one cache node. Spread or localize it. |
| cache-13 | Missing keys | Fix | cache penetration | Lookups for missing ids bypass the cache. Cache negatives or filter them. |
| cache-15 | Personal but cached | Build | edge compute | Personalize the header at the edge without killing the CDN hit ratio. |
| cache-16 | Serve stale | Tune | stale-while-revalidate | Origin goes down at 0:30. Keep serving within a freshness limit. |
| cache-17 | Where do sessions live | Choose | session stores | Cache, database, or signed cookies for 5M sessions. |
| cache-19 | Remove a useless cache | Fix | low hit ratio | A write-heavy path gets slower with a cache. Remove it there. |
| cache-20 | Flash crowd | Survive | CDN, origin protection | A post goes viral. Survive 50x traffic in waves. |

### A.4 Store: storage engines, databases, models (22)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| store-01 | Pick the store | Choose | data models | Orders with joins and transactions: relational, document or key-value? |
| store-02 | The missing index | Fix | indexes | Full scans at 0:20. Add the right index; p99 under 50 ms. |
| store-03 | Unused indexes | Tune | write amplification | Each index slows writes. Keep reads fast and writes under target. |
| store-04 | B-tree or LSM | Choose | storage engines | Write-heavy metrics vs read-heavy catalog: pick an engine for each. |
| store-05 | Compaction debt | Fix | LSM compaction | Write stalls from compaction lag. Tune compaction and disk. |
| store-07 | Read replicas | Build | replication | Reads 10x writes. Add replicas; replica lag under 1 s. |
| store-08 | Where is my post | Fix | read-your-writes | Users do not see their own posts. Route their reads correctly. |
| store-09 | One hot row | Fix | lock contention | A counter row blocks every write. Remove the contention. |
| store-11 | Page 5,000 | Fix | pagination | OFFSET pagination crawls on deep pages. Use keyset pagination. |
| store-12 | Rename a column live | Order | online migrations | Expand, backfill, dual write, switch reads, contract. |
| store-13 | Denormalize | Choose | read models | A feed needs 6 joins per read. Keep joins or build a read model? |
| store-14 | Any attribute | Build | document model | A catalog with varied attributes per product type. |
| store-15 | Points per second | Build | time-series storage | Ingest 200k points/s, keep 1 year, downsample after 7 days. |
| store-16 | Find the post | Build | inverted index | Full-text search over 10M posts; index lag under 5 s. |
| store-17 | Near me | Build | geospatial index | Nearby search over 2M places; p99 under 100 ms. |
| store-18 | Blob or row | Choose | object storage | Store images in the database or in object storage? |
| store-19 | Cold storage | Estimate | storage tiers | Cost of 500 TB with 90 percent cold after 30 days, with and without tiering. |
| store-20 | Backups that count | Build | RPO, RTO | RPO 5 min and RTO 1 h on a 500 GB database. |
| store-22 | Forget me | Fix | deletion pipelines | Deleted user data lives on in caches and search. Make deletion complete. |
| store-23 | The ledger log | Build | event sourcing | Account balances from an event log with snapshots; replay under 1 min. |
| store-24 | Follow the changes | Build | change data capture | Keep search and cache in sync with the DB without dual writes. |
| store-26 | Wide rows | Build | partitioned tables | Chat history in a wide-column store; bucket by time to avoid huge partitions. |

### A.5 Scale: load balancing, sharding, partitioning (19)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| scale-01 | Behind the balancer | Build | load balancing | Three app replicas behind a balancer; survive one replica loss. |
| scale-02 | Uneven work | Choose | LB algorithms | Requests vary 1 to 50 ms. Round robin or least connections? |
| scale-04 | Health checks | Tune | failover detection | Interval and threshold: fast failover, no false alarms. |
| scale-05 | Sticky trouble | Fix | sticky sessions | After a deploy, sticky sessions pile onto one node. Fix the balance. |
| scale-06 | Boot time | Tune | autoscaling lag | Spike at 0:20, boot takes 90 s. Tune min replicas and target use. |
| scale-07 | 50k reads | Build | read scaling | Reach 50k reads/s with replicas and caches under budget. |
| scale-08 | The shard key | Choose | sharding | Shard orders by user, by time or by hash? A hot shard shows the cost. |
| scale-09 | Range or hash | Choose | partitioning | Range queries vs even spread for a log table. |
| scale-10 | Add a node | Build | consistent hashing | Add a cache node and remap under 30 percent of keys. |
| scale-14 | Ask everyone | Fix | scatter-gather | A query fans out to 32 shards; p99 explodes. Add a global index. |
| scale-15 | The tail at scale | Estimate | tail amplification | Chance a request waits on at least one slow shard out of 100. |
| scale-16 | Hedged requests | Tune | hedged requests | Send a backup request after X ms; p99 down, load up under 10 percent. |
| scale-18 | Writes everywhere | Choose | multi-region writes | Single leader, multi-leader, or home region per user? |
| scale-19 | Cell architecture | Build | cell architecture | Split users into cells so one bad cell hits at most 25 percent. |
| scale-20 | Bulkheads | Build | isolation pools | Batch jobs starve checkout. Separate the pools. |
| scale-21 | Split the monolith? | Choose | service boundaries | Network hops add p99; team speed adds value. Pick the split. |
| scale-22 | Sortable ids | Build | ID generation | Unique, roughly time-sorted ids at 100k/s in 3 regions, no central counter. |
| scale-23 | Unique handles | Build | global uniqueness | Claim handles across regions with no duplicates and low latency. |
| scale-24 | Ten times the traffic | Survive | growth | Traffic grows 10x over five waves. |

### A.6 Queue: async work, messaging, streaming (17)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| queue-01 | Queue the email | Build | async processing | Signup waits on email sending. Queue it; signup p99 under 150 ms. |
| queue-02 | Drain the backlog | Tune | consumers | Drain a 2M backlog in 10 min at least cost. |
| queue-03 | Poison message | Fix | dead letter queues | One bad message blocks the queue. Add a DLQ and a retry limit. |
| queue-04 | Duplicate delivery | Fix | at-least-once, idempotency | Redelivery double charges. Add idempotency keys; duplicates to zero. |
| queue-05 | In order | Choose | ordering | Keep per-user order with parallel consumers. |
| queue-07 | Lagging consumer | Fix | consumer lag | Lag grows all day. Scale consumers within the partition count. |
| queue-08 | One event, four services | Build | pub/sub | One order event feeds 4 services; each can fail alone. |
| queue-09 | Log or queue | Choose | logs vs queues | Replayable events for analytics or a work queue for jobs? |
| queue-10 | Log retention | Tune | retention | Retention vs disk vs a 3-day replay need. |
| queue-11 | Backpressure | Build | backpressure | Producers outrun consumers. Bound the queue and reject early. |
| queue-12 | Remind me later | Build | delayed jobs | 10M reminders at set times; no early or double sends. |
| queue-13 | The saga | Build | sagas | Order, payment and shipping with compensation on failure. |
| queue-14 | The outbox | Build | transactional outbox | Publish events exactly when the DB write commits. |
| queue-16 | Visibility timeout | Tune | visibility timeout | Long jobs get redelivered mid-run. Tune the timeout and heartbeats. |
| queue-17 | Priority with fairness | Build | priority queues | Paid jobs first, free jobs never starve. |
| queue-19 | Retry storm | Fix | backoff and jitter | A downstream blip triggers a retry storm. Fix it with backoff and jitter. |
| queue-20 | Event storm | Survive | streaming capacity | Event rates surge in waves; keep lag under 30 s. |

### A.7 Quorum: replication, consistency, consensus, transactions (22)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| quorum-01 | Sync or async copy | Build | replication modes | Sync or async replica? Fail the leader at 0:40; lost writes must be zero. |
| quorum-02 | Promoted too soon | Fix | failover data loss | Async failover lost writes. Fix with semi-sync within the latency target. |
| quorum-03 | Two leaders | Fix | split brain, fencing | After a partition, two leaders accept writes. Add fencing. |
| quorum-04 | Cut the network | Build | partitions, majority | Cut a 5-node cluster in two. Writes only on the majority side. |
| quorum-05 | Election timeout | Tune | leader election | Too short gives split votes; too long gives slow failover. |
| quorum-06 | Raft election | Order | Raft election | Order the steps of a leader election. |
| quorum-08 | Quorum sizes | Tune | quorum reads and writes | N = 3. Choose W and R: no stale reads, lowest latency. |
| quorum-10 | Cart or balance | Choose | CAP trade-offs | A shopping cart and a bank balance under partition. |
| quorum-11 | Is it linearizable | Choose | linearizability | Which read paths give linearizable reads? |
| quorum-13 | Back in time | Fix | monotonic reads | A comment appears, then vanishes. Pin reads to stop it. |
| quorum-14 | Skewed clocks | Fix | clock skew, LWW | Last-write-wins loses writes with 300 ms skew. Use better versions. |
| quorum-15 | Lamport time | Order | logical clocks | Order events by Lamport timestamps. |
| quorum-16 | Lost update | Fix | lost updates | Two editors overwrite each other. Lock or compare-and-set. |
| quorum-17 | Write skew | Fix | write skew | Both doctors go off call. Find the isolation level that stops it. |
| quorum-18 | Double booking | Fix | phantoms | A range check lets two bookings in. Stop the phantom. |
| quorum-19 | Isolation levels | Choose | isolation | Match 4 workloads to the weakest safe isolation level. |
| quorum-20 | Two-phase commit | Order | two-phase commit | Order the steps of 2PC with a failure point. |
| quorum-22 | The lock with a token | Build | distributed locks | A lease with fencing tokens for a job runner; no double runs. |
| quorum-24 | Count everywhere | Build | CRDT counters | A multi-region like counter with no coordination. |
| quorum-25 | Edit together | Choose | CRDT vs OT vs locks | Pick the approach for a collaborative editor. |
| quorum-26 | Gossip | Tune | membership | Gossip fan-out vs time for all nodes to learn of a failure. |
| quorum-28 | Partition storm | Survive | partitions | Random partitions in waves; keep correctness counters at zero. |

### A.8 Guard: reliability and resilience (18)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| guard-01 | No timeout | Tune | timeouts | Threads hang on a slow dependency. Set timeouts inside the latency budget. |
| guard-02 | Retry budget | Tune | retries | Retries with backoff and a budget; success up, load under target. |
| guard-04 | Break the circuit | Build | circuit breakers | Fail fast when the payment API is down; recover on its return. |
| guard-05 | Token bucket | Build | rate limiting | Limit each API key; noisy keys cannot hurt others. |
| guard-06 | Shed load | Build | load shedding | Under overload, drop low-priority traffic to protect checkout. |
| guard-07 | Degrade well | Build | graceful degradation | Recommendations fail; show a popular list instead. |
| guard-08 | Single points | Fix | redundancy | One balancer, one DB. Remove single points within budget. |
| guard-09 | Lose a zone | Build | multi-AZ | Survive the loss of one availability zone with zero errors after 30 s. |
| guard-10 | Lose a region | Build | disaster recovery | Active-passive DR: RPO 1 min, RTO 15 min. |
| guard-11 | Active-active | Choose | multi-region active | Pay for active-active or accept a failover gap? |
| guard-12 | Health check lies | Fix | health checks | The check passes while the DB is down. Make it honest without cascades. |
| guard-13 | Cascade | Fix | cascading failure | One slow service takes down all. Bulkheads and timeouts. |
| guard-14 | Bad deploy | Fix | canary releases | A bad build hits all users. Canary and automatic rollback. |
| guard-15 | Blue and green | Order | blue-green deploys | Order the steps of a blue-green switch with rollback. |
| guard-16 | Kill switch | Choose | feature flags | A risky feature misbehaves. Which control stops it fastest? |
| guard-17 | Count the nines | Estimate | availability math | Downtime per month at 99.95 percent; availability of a chain of 4 services. |
| guard-19 | Chaos day | Survive | chaos engineering | Random failures every wave; keep the SLO. |
| guard-20 | Multi-cause incident | Fix | incident response | A multi-cause incident with an edit budget of 3. |

### A.9 Lock: security and identity (18)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| lock-02 | Stolen token | Fix | token lifetimes | A stolen token works for 30 days. Short tokens, refresh and revoke. |
| lock-03 | OAuth code flow with PKCE | Order | OAuth with PKCE | Order the authorization code flow with PKCE. |
| lock-04 | No more phishing | Choose | passkeys, MFA | Pick the sign-in method that stops phishing for admins. |
| lock-05 | Hash it right | Choose | password hashing | Pick hashing settings that survive a login peak on 2 vCPU. |
| lock-06 | Guess the code | Build | brute force defense | Rate limit code guesses without revealing which emails exist. |
| lock-07 | The flood | Survive | DDoS | Layer 7 flood waves; keep real users served. |
| lock-08 | Bots at the door | Build | bot defense | Protect signup; block 95 percent of bots, under 1 percent of humans. |
| lock-09 | Leaked secret | Fix | secret management | A key leaked. Move to a secret store and rotate with zero downtime. |
| lock-10 | Keys for keys | Build | envelope encryption | Encrypt records with data keys; respect the key service rate limit. |
| lock-11 | Mutual TLS | Build | service identity | mTLS between services; CPU cost within budget. |
| lock-12 | Too much power | Fix | least privilege | One service has admin DB rights. Scope its access. |
| lock-13 | Many tenants | Choose | tenant isolation | Shared tables, schema per tenant, or DB per tenant? |
| lock-15 | Private downloads | Build | signed URLs | Serve private files from object storage with expiring links. |
| lock-16 | Fetch anything | Fix | SSRF | An image fetcher reads internal endpoints. Add an egress allowlist. |
| lock-17 | Who did what | Build | audit logs | A tamper-evident audit log at 5k events/s. |
| lock-18 | Keys between phones | Order | E2E key exchange | Order the key setup steps of an end-to-end encrypted chat. |
| lock-19 | Trust the build | Choose | supply chain | Pinning, verification and provenance for dependencies. |
| lock-20 | Contain a breach | Fix | incident containment | Contain a breach: rotate keys, revoke sessions, keep the site up. |

### A.10 Watch: observability and operations (10)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| watch-01 | Missing metrics | Fix | metrics | No metrics. Add the right ones to find the bottleneck. |
| watch-02 | Which signals | Choose | RED and USE | Pick the metrics for a service and for a disk. |
| watch-03 | Metric cardinality | Fix | metric cardinality | A user id label explodes the metrics bill. Fix the labels. |
| watch-04 | Log bill | Tune | log sampling | Sampling vs cost vs the ability to debug errors. |
| watch-05 | Find the slow span | Build | tracing | Trace a 7-service call; find and fix the slow hop. |
| watch-06 | Alert fatigue | Choose | burn-rate alerts | 40 noisy alerts a day. Move to SLO burn-rate alerts. |
| watch-10 | Global config push | Fix | config changes | A global config push breaks all regions. Stage it. |
| watch-11 | Next six months | Estimate | capacity planning | Plan capacity for 15 percent monthly growth. |
| watch-12 | Before the users | Build | synthetic checks | Detect a regional outage within 60 s. |
| watch-14 | The quiet failure | Fix | data integrity | Silent corruption. Detect it with checksums and reconciliation. |

### A.11 Pixel: frontend and mobile systems (12)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| pixel-01 | First paint | Choose | SSR, CSR, static | Render a landing page fast on 4G. |
| pixel-02 | JavaScript budget | Tune | JS budgets | JS size vs time to interactive on a mid phone. |
| pixel-03 | Heavy images | Build | responsive images | Resize at the CDN; cut bytes 70 percent. |
| pixel-04 | The waterfall | Fix | request waterfalls | Six sequential API calls on load. Parallelize or aggregate. |
| pixel-05 | Backend for frontend | Build | BFF | A mobile BFF that cuts round trips and payload size. |
| pixel-06 | Offline notes | Build | offline sync | A notes app that edits offline and merges on reconnect. |
| pixel-07 | Endless feed | Build | feed pagination | Cursor pages, prefetch and a memory budget. |
| pixel-10 | Optimistic | Choose | optimistic UI | Instant feedback vs rollback on failure. |
| pixel-12 | Old clients | Fix | API versioning | An API change breaks old app versions. Version it. |
| pixel-13 | Five million pings | Build | push notifications | Send 5M pushes in 5 minutes under provider limits. |
| pixel-14 | Chat client | Build | client messaging | Order, retries and a local store for a chat client. |
| pixel-16 | 10k ticks | Build | conflation | Stream 10k price ticks per second to browsers without melting them. |

### A.12 Model: traditional ML systems (19)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| model-01 | Tonight or now | Choose | batch vs online inference | Nightly scores or real-time inference for recommendations? |
| model-02 | Feature store | Build | online/offline features | Serve features under 10 ms with 1 min freshness. |
| model-03 | Skew | Fix | training-serving skew | Features are computed two ways. Share one definition. |
| model-04 | From the future | Fix | point-in-time joins | Training leaks future data. Fix the join. |
| model-05 | Drift | Fix | data drift | Accuracy falls over 3 months. Monitor and retrain on a trigger. |
| model-06 | The threshold | Tune | precision vs recall | Fraud threshold vs the cost of false alarms and misses. |
| model-07 | Shadow | Build | shadow deployment | Run a new model in shadow before the switch. |
| model-08 | How long to test | Estimate | A/B test sizing | Days needed to detect a 1 percent lift. |
| model-09 | Canary model | Order | model rollout | Order the rollout with guardrail metrics. |
| model-10 | CPU or GPU | Choose | inference hardware | Boosted trees on CPU or a GPU batch server? |
| model-11 | 50 ms | Tune | model latency | Model size vs p99 inside a 50 ms budget. |
| model-12 | Retrieve then rank | Build | two-stage recommenders | Candidate retrieval plus ranking under 80 ms. |
| model-13 | Recall vs speed | Tune | ANN search | Tune the search breadth: recall over 95 percent, p99 under 20 ms. |
| model-14 | Re-embed | Build | batch embedding | Re-embed 100M items in a day on a budget. |
| model-15 | New here | Choose | cold start | What to show new users and new items. |
| model-16 | Feedback loop | Fix | feedback loops | The model only learns from what it shows. Add exploration. |
| model-17 | Late labels | Choose | label delay | Chargebacks arrive after 45 days. Train on what? |
| model-18 | Fresh features | Tune | stream features | Update interval vs cost vs model gain. |
| model-20 | Shifting fraud attacks | Survive | adaptive defenses | The attack pattern shifts each wave; keep losses under target. |

### A.13 Agent: LLM and agentic systems (22)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| agent-01 | Tokens cost money | Estimate | token economics | Monthly cost of 1M chats at given token counts and prices. |
| agent-03 | Batch it | Tune | continuous batching | Batch size vs time to first token vs throughput on one GPU. |
| agent-04 | KV memory | Estimate | KV cache | Memory per request at 8k context; concurrent requests per GPU. |
| agent-05 | Two GPUs | Build | LLM serving | Serve 50 req/s on two GPUs with a target TTFT. |
| agent-06 | Shared prefix | Tune | prompt caching | Cache a long system prompt; cut cost and TTFT. |
| agent-07 | Small first | Build | model routing | A cheap model first, escalate on low confidence; keep quality. |
| agent-08 | Provider down | Fix | fallbacks | The only LLM provider fails at 0:30. Add a fallback chain. |
| agent-09 | Tokens per minute | Build | rate limits, backpressure | Stay under provider limits with a queue and backpressure. |
| agent-10 | RAG basics | Build | retrieval-augmented generation | Chunk, embed, retrieve, generate; answer accuracy over target. |
| agent-12 | Hybrid search | Build | keyword + vector + rerank | Add keyword search and a reranker; accuracy up within latency. |
| agent-13 | Semantic cache | Tune | semantic caching | Similarity threshold vs wrong cached answers. |
| agent-14 | Tools | Build | tool calling | An agent with 4 tools; tool timeouts and retries. |
| agent-15 | Agent loop limits | Fix | loop guards, budgets | An agent loops and burns 400 USD. Add step and budget caps. |
| agent-16 | Survive a crash | Build | durable execution | Long tasks survive worker crashes with checkpoints. |
| agent-17 | Sent twice | Fix | idempotent tools | A retried tool call sends an email twice. Add idempotency. |
| agent-18 | The sandbox | Build | code execution | Run generated code safely with a warm pool under p99. |
| agent-19 | Poisoned page | Fix | prompt injection | A retrieved page tells the agent to leak data. Gate the tools. |
| agent-20 | Ask a human | Build | human-in-the-loop | Approvals for risky actions without stalling the queue. |
| agent-21 | Evals | Build | offline evals | An eval set and a judge gate every model or prompt change. |
| agent-22 | One or many | Choose | multi-agent design | One agent, planner-executor, or a team: success vs cost vs latency. |
| agent-23 | What to remember | Choose | agent memory | Short-term vs long-term memory for a support agent. |
| agent-24 | Launch day | Survive | LLM capacity | An AI app goes viral; waves of traffic with a hard budget. |

### A.14 Chain: crypto, payments, ledgers (16)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| chain-01 | Double entry | Build | ledgers | Every transfer as balanced entries; balances always reconcile. |
| chain-03 | Card payment states | Order | payment lifecycle | Authorize, capture, settle, refund. |
| chain-04 | Reconcile | Build | reconciliation | Match 2M daily records with the provider file; flag every mismatch. |
| chain-05 | Deposit confirmations | Estimate | confirmations | Confirmations and block time to wait before crediting a deposit. |
| chain-06 | Fee market | Tune | mempool fees | Fee bid vs confirmation time vs cost. |
| chain-07 | Reorg | Fix | chain reorganizations | A credited deposit vanishes in a reorg. Fix the crediting policy. |
| chain-08 | Coins or accounts | Choose | UTXO vs account model | Pick the model for a payments use case. |
| chain-09 | RPC at scale | Build | node scaling | Serve 20k read req/s with node pools and caching. |
| chain-10 | Indexer | Build | chain indexing | Index events into a database; catch up 1M blocks in a day. |
| chain-11 | Hot and cold | Build | wallet custody | Hot and cold split with withdrawal limits; theft risk under target. |
| chain-12 | Who signs | Choose | HSM, MPC, multisig | Custody design for an exchange. |
| chain-13 | Stuck nonces | Fix | nonce management | Stuck transactions from a nonce gap. Add a nonce manager. |
| chain-15 | Rollups | Choose | optimistic vs ZK | Withdrawal speed vs cost for a rollup choice. |
| chain-17 | Price feed | Build | oracles | Aggregate prices with staleness bounds; no single bad feed moves the price. |
| chain-18 | Match engine | Build | order matching | Sequencer and order book; p99 under 1 ms. |
| chain-20 | Market spike | Survive | exchange capacity | 20x volume in waves; no lost orders. |

### A.15 Flow: data engineering (16)

| Id | Title | Type | Concepts | Setup and win |
|---|---|---|---|---|
| flow-01 | ETL or ELT | Choose | pipeline design | Transform before or after loading? |
| flow-02 | By six a.m. | Build | batch processing | Process 2 TB before 06:00 at least cost. |
| flow-03 | Late events | Tune | watermarks | Watermark vs completeness vs freshness. |
| flow-04 | Windows | Choose | windowing | Tumbling, sliding or session windows for 3 metrics. |
| flow-05 | Count each click once | Build | exactly-once aggregation | Aggregate ad clicks with no double counting. |
| flow-06 | Lakehouse | Build | lakehouse | Object storage, a table format and a query engine under budget. |
| flow-07 | Rows or columns | Choose | OLTP vs OLAP | A dashboard scans 2B rows. Pick the store. |
| flow-08 | Prune it | Fix | partition pruning | Queries scan the whole table. Partition by date. |
| flow-09 | Small files | Fix | compaction | Millions of tiny files slow queries. Compact them. |
| flow-10 | Backfill | Build | backfills | Recompute a year without hurting the live pipeline. |
| flow-11 | New field | Fix | schema evolution | An upstream field breaks the pipeline. Add compatibility rules. |
| flow-12 | Trending | Build | top-K, sketches | Trending tags with a count-min sketch and a heap. |
| flow-13 | Unique visitors | Estimate | HyperLogLog | Memory for exact sets vs HyperLogLog at 1 percent error. |
| flow-14 | Bad batch | Build | data quality | Check and quarantine bad batches before they spread. |
| flow-15 | Five seconds fresh | Build | streaming analytics | Stream events to an OLAP store with 5 s freshness. |
| flow-16 | Year-end crunch | Survive | data capacity | Year-end volume in waves; finish every job on time. |

### A.16 Metal: one node, a VPS, racks and the datacenter (14)

| Id | Title | Type | Span | Setup and win |
|---|---|---|---|---|
| metal-01 | Fifty dependent reads | Estimate | node | One request makes 50 lookups in a chain: 40 hit RAM at 100 ns, 10 go to NVMe at 100 µs. Total about 1.0 ms: the slow tier sets the time. |
| metal-02 | Inside one box | Order | node | Order L1, L2, L3, DRAM, a same-rack round trip, an NVMe read, a same-AZ round trip. No values on labels. The worked answer shows the rack network beats a local SSD read. |
| metal-03 | Scan or seek | Estimate | node | 1 GB read sequentially at 20 GB/s (50 ms) vs as random 64 B reads at 100 ns each (about 1.7 s). |
| metal-04 | Working set | Tune | chip | Drag the working-set size: latency steps at the L1, L2, L3 and DRAM edges. Keep the per-access p99 under 20 ns. |
| metal-05 | False sharing | Fix | chip | Two cores update counters on one cache line; throughput collapses. Pad or split them. |
| metal-06 | Which limit first | Build | node | A file server: 25 Gbps NIC (3.1 GB/s), NVMe at 7 GB/s, a page cache. Find and lift the real ceiling. |
| metal-07 | Group commit | Tune | node | An fsync costs about 1 ms. Batch commits: throughput vs p99. |
| metal-08 | Kernel or bypass | Choose | node | A 20 µs round-trip budget for a storage path: kernel TCP (about 50 µs typical), kernel bypass (5 to 13 µs), RDMA (2 to 3 µs). Each wrong pick fails for its own reason. |
| metal-09 | Wire time | Estimate | rack | A 1,500 B frame at 10, 100 and 400 Gbps (1.2 µs, 120 ns, 30 ns); store-and-forward adds one frame time per hop. |
| metal-10 | Read the spec sheet | Choose | node | A VPS with 2 shared vCPU, 4 GB, 1 Gbps and 20 TB per month. 300 req/s of 200 KB fits the port (480 Mbps) but uses 155 TB per month: the quota runs out on day 4. |
| metal-11 | Spread across racks | Build | datacenter | 3 racks, power feeds A and B; place 3 database replicas. A top-of-rack switch fails at 0:20, feed A at 0:40. Keep a majority. Rack and power domains are different things. |
| metal-12 | Uplink ratio | Estimate | rack | A switch with 48 x 25 Gbps down and 8 x 100 Gbps up is 1.5:1. When does a shuffle saturate the uplinks? |
| metal-13 | Incast | Fix | rack | 100 workers answer one aggregator at once; the switch buffer drops packets. Limit or stagger the fan-in. |
| metal-14 | Datacenter day | Survive | datacenter | Switch, rack and power failures in waves. |

### A.17 Fabric: GPU setups (10)

| Id | Title | Type | Span | Setup and win |
|---|---|---|---|---|
| fabric-01 | Fits in HBM | Estimate | node | A 70B model at 16 bit is 140 GB; one GPU has 80 GB of HBM. Add the KV cache for 32 users at 8k tokens. |
| fabric-02 | Decode speed limit | Estimate | node | An 8B model at 16 bit is 16 GB; at 3.35 TB/s one token costs at least 4.8 ms at batch 1 (about 209 tokens/s). |
| fabric-03 | Split the model | Choose | rack | 140 GB model, 80 GB GPUs: tensor parallel over NVLink (about 21 ms per token), pipeline over 400 Gb/s network (about 42 ms), or offload over PCIe (about 1.1 s). The sim runs the pick. |
| fabric-04 | All-reduce time | Estimate | rack | Ring all-reduce of 10 GB on 8 GPUs: about 39 ms over NVLink, about 350 ms over 400 Gb/s ports. |
| fabric-05 | Pipeline bubble | Tune | rack | Idle share (p - 1) / (m + p - 1): 4 stages and 4 micro-batches idle 43 percent; 32 micro-batches idle 9 percent. Trade memory for idle time. |
| fabric-06 | Keep it inside | Build | rack | 16 GPUs in 2 nodes: tensor parallel inside each NVLink domain, data parallel across the network. |
| fabric-07 | Straggler | Fix | rack | One slow GPU stalls every step. Find it and drain it. |
| fabric-08 | Rail design | Build | datacenter | 64 GPUs on a rail-aligned leaf-spine fabric at 400 Gb/s per GPU, no oversubscription, under a switch budget. |
| fabric-09 | Checkpoint storm | Fix | datacenter | Every rank writes its checkpoint at once and the storage network saturates. Stagger or stream them. |
| fabric-10 | Training week | Survive | datacenter | GPU, link and node failures over a long run: checkpoint interval vs lost work. |

### A.18 Light: planet scale (12)

Light in glass fiber travels at about 0.68 c (refractive index about 1.47). In air (microwave) and in vacuum (laser links between satellites) it travels at about c. Fiber routes are also longer than the great circle. So long paths through space can arrive first, and short ones lose to the up and down legs. Numbers: Appendix D.2.

| Id | Title | Type | Span | Setup and win |
|---|---|---|---|---|
| light-01 | Light in glass | Estimate | planet | Light goes about 300 km per ms in vacuum and about 204 km per ms in fiber. On a 1,200 km route, how much does a microwave link save one way? (5.9 ms vs 4.0 ms.) |
| light-02 | Rank long paths | Order | planet | Microwave 1,200 km; fiber 1,200 km; subsea fiber London to New York; laser mesh London to Singapore; subsea fiber London to Singapore; one geostationary hop. No values on labels. |
| light-03 | Not a straight line | Choose | planet | Two city pairs with the same great-circle distance and different fiber routes (route factor 1.1 vs 1.6). Which has the lower round-trip floor? |
| light-04 | The latency floor | Estimate | planet | London to Sydney is about 17,000 km: the round trip is at least 113 ms in vacuum and about 167 ms in straight fiber. No protocol beats it; move the data. |
| light-05 | Microwave or fiber | Choose | planet | A tower chain saves about 2.5 ms one way between Chicago and New Jersey, but rain fade lowers availability. Use it for trading traffic, keep fiber for settlement. |
| light-06 | Up is a cost | Estimate | planet | At 550 km altitude, the up and down legs add at least 1,100 km (about 3.7 ms one way). |
| light-07 | Where space wins | Tune | planet | Drag the distance and the fiber route factor. Find where the laser path beats fiber: about 2,900 km against straight fiber, about 1,300 km against a typical route. |
| light-08 | Laser mesh | Build | planet | London to New York: place ground stations and a laser path that beats the best fiber (29.5 ms one way). Each laser link carries up to 200 Gbps, so send only the latency-sensitive traffic. |
| light-09 | Hollow core | Choose | planet | Hollow-core fiber (0.997 c) on a 50 km metro link saves about 78 µs one way. Worth it between exchange datacenters, not for a web app. |
| light-10 | Leader placement | Build | planet | A quorum across three continents: place the leader to keep commit latency lowest under the light floor. |
| light-11 | Cable cut | Survive | planet | A subsea cable fails and traffic takes a longer path. Keep the SLO, with a satellite path as backup. |
| light-12 | Lunar relay | Build | planet | Earth to the Moon is about 1.28 s one way. Design a chat that never waits for a round trip in the hot path. |

### A.19 Cuts, merges and renames

Cut ids are never reused. Delete their content files. A merged level keeps the first id and takes the other level's best idea.

Merges (removed id into kept id): watch-13 into signal-13; wire-03 into wire-02; scale-17 into wire-09; cache-01 into signal-01; cache-12 into cache-06; cache-14 into cache-13; store-10 into store-09; store-21 into store-20; store-06 into store-05; scale-03 into scale-02; scale-11 and scale-12 into scale-10; scale-13 into scale-20; queue-06 into queue-07; queue-15 into queue-04; guard-03 into queue-19; quorum-07 into quorum-04; quorum-09 into quorum-10; guard-18 into watch-06; watch-07 into guard-17; watch-08 and watch-09 into guard-14; model-19 into model-09; agent-11 into agent-10; chain-14 into chain-06; chain-16 into chain-15; pixel-11 into guard-15.

Cuts (same lesson elsewhere): signal-04, wire-19, wire-23, wire-24, wire-25 (these three live on as stages of challenges 38, 36 and 4), cache-18, lock-01, store-25, quorum-12, lock-14, queue-18, quorum-21, quorum-23, quorum-27, pixel-08, pixel-09, pixel-15, agent-02, chain-02, chain-19.

Rewrites: wire-11 (its answer must come from the run, not a protocol table); scale-07 (its tier-3 hint must not be "add a cache" again).

Renames: signal-01 Overloaded database; signal-08 One big or three small; signal-09 Requests in flight; signal-10 Worker pool size; signal-11 Safe load limit; wire-02 Connection reuse; wire-04 HTTP/2 multiplexing; wire-05 HTTP/3 on a lossy link; wire-06 TLS 1.3 handshake; wire-12 Compression level; store-03 Unused indexes; cache-03 TTL and stale reads; cache-10 LRU or LFU; cache-13 Missing keys; cache-19 Remove a useless cache; queue-01 Queue the email; queue-04 Duplicate delivery; queue-08 One event, four services; queue-10 Log retention; queue-11 Backpressure; queue-16 Visibility timeout; queue-17 Priority with fairness; queue-19 Retry storm; quorum-01 Sync or async copy; quorum-04 Cut the network; quorum-06 Raft election; quorum-17 Write skew; quorum-08 Quorum sizes; quorum-20 Two-phase commit; scale-19 Cell architecture; scale-24 Ten times the traffic; chain-03 Card payment states; chain-05 Deposit confirmations; lock-03 OAuth code flow with PKCE; watch-01 Missing metrics; watch-03 Metric cardinality; watch-10 Global config push; scale-16 Hedged requests; pixel-02 JavaScript budget; model-16 Feedback loop; guard-20 Multi-cause incident; agent-15 Agent loop limits; lock-20 Contain a breach; model-20 Shifting fraud attacks; chain-13 Stuck nonces.

## Appendix B. End of the levels

## Appendix C. Part catalog

Each part file (`packages/content/catalog/parts/{id}.json`) has: `id`, `family`, `behaviour`, `tier`, `glyph`, `ports[]` (`id`, `dir`, `protocols[]`, `maxLinks`, `defaultSide`), `props` (schema with defaults, ranges, `editable`), `capacity`, `latency` (`median`, `p99` in ms), `memory`, `costUsdMonth` or a price table reference, `failure` (`mtbfHours`, `recoveryS`), `unlockWorld`. The price table sets all costs.

| Family | Ids | Behaviour | Key defaults |
|---|---|---|---|
| Clients | `client.web`, `client.mobile`, `client.iot`, `client.partner`, `client.browser-rt` | client | RTT by type (5.6), retry policy, timeout 10 s |
| Hosts | `host.vps.1-2`, `host.vps.2-4`, `host.vps.2-8`, `host.vps.4-8`, `host.vps.4-16`, `host.vps.8-32`, `host.ded.2-8`, `host.ded.8-32`, `host.gpu.l4`, `host.gpu.h100` | zone (capacity) | shared vCPU steal 0 to 25 percent; NIC 1 Gbps (shared), 10 Gbps (dedicated); disk NVMe 50k IOPS |
| Edge | `edge.dns`, `edge.geodns`, `edge.anycast`, `edge.cdn`, `edge.fn`, `edge.waf` | dns, cdn, edge_fn, security | CDN edge hit latency 5 to 20 ms; edge fn cold start 5 ms |
| Network | `net.lb.l4`, `net.lb.l7`, `net.gateway`, `net.nat`, `net.vpn` | lb | L4 1 M pps; L7 30k req/s per vCPU; health check 5 s x 3 |
| Services | `svc.api.fast` (compiled), `svc.api.node`, `svc.api.python`, `svc.worker`, `svc.ws-gateway`, `svc.bff`, `svc.auth`, `svc.ratelimit`, `svc.scheduler`, `svc.pooler` | service, security | CPU per simple JSON request: 0.3 ms (compiled), 1 ms (node), 3 ms (python); RAM per WebSocket 20 KB |
| Caches | `cache.redis`, `cache.memcached`, `cache.local`, `cache.semantic` | cache | 100k ops/s per vCPU; 60 B overhead per key; p99 0.5 ms same AZ |
| Relational | `db.postgres`, `db.mysql`, `db.sqlite` | sql_db | point reads 15k/s per vCPU; writes 2.5k/s per vCPU with fsync; 200 connections; replication sync, semi-sync, async |
| Other DBs | `db.kv`, `db.widecolumn`, `db.document`, `db.timeseries`, `db.search`, `db.olap`, `db.vector`, `db.graph` | kv_db, search, olap, vector_db | OLAP scan 1 GB/s per vCPU; vector HNSW 1k QPS per vCPU at 95 percent recall |
| Storage | `store.object`, `store.object.cold`, `store.block`, `store.file` | object_store | first byte 20 to 60 ms; 3,500 writes/s and 5,500 reads/s per prefix |
| Messaging | `log.kafka`, `queue.rabbit`, `queue.managed`, `pubsub.managed` | log, queue | 10 MB/s per partition; broker 300 MB/s; queue node 20k msg/s |
| Processing | `stream.proc`, `batch.engine`, `batch.cron`, `etl.cdc` | stream_proc, batch | checkpoint 30 s; watermark 10 s |
| ML | `ml.features`, `ml.model.cpu`, `ml.model.gpu`, `ml.trainer`, `ml.registry`, `ml.embed` | feature_store, cpu_infer, gpu_infer, batch | boosted trees 1 ms per prediction; online features p99 5 ms |
| LLM and agents | `llm.api`, `llm.gateway`, `llm.server`, `agent.orchestrator`, `agent.sandbox`, `agent.workflow`, `agent.approvals`, `agent.memory` | llm_api, gpu_infer, agent, sandbox | 8B model on one H100: about 2,500 tokens/s aggregate at batch 32; TTFT 150 ms; sandbox cold start 300 ms, warm 20 ms |
| Chain | `chain.node.utxo`, `chain.node.account`, `chain.rpc`, `chain.indexer`, `chain.l2` | chain_node | block time 600 s (UTXO-like) or 12 s (account-like); reorg probability per block 0.5 to 2 percent at depth 1 |
| Finance | `fin.ledger`, `fin.matching`, `fin.oracle`, `pay.provider`, `pay.recon`, `wallet.hot`, `wallet.cold`, `wallet.hsm`, `wallet.mpc` | sql_db, matching, wallet | matching 1M orders/s per core, p99 50 µs; HSM 1k signatures/s |
| Security | `sec.kms`, `sec.secrets`, `sec.bot`, `sec.idp` | security | KMS 10k req/s limit; bot filter blocks 95 percent with 0.5 percent false positives |
| Observability | `obs.metrics`, `obs.logs`, `obs.traces`, `obs.alerts`, `obs.synthetic` | observability | ingest cost per GB from the price table |
| Real-time | `rtc.sfu`, `rtc.turn`, `rtc.stun`, `iot.mqtt`, `game.server`, `media.transcoder`, `media.packager` | service variants | SFU 500 streams per vCPU forward; transcode 1080p at 2x real time per 4 vCPU |
| External | `ext.api`, `ext.email`, `ext.push`, `ext.sms` | llm_api-like external | rate limits and error rates set by the level |
| Hardware (path lab only) | `hw.core`, `hw.l1`, `hw.l2`, `hw.l3`, `hw.dram`, `hw.numa`, `hw.nvme`, `hw.nic`, `hw.pcie` | path lab | L1 1 ns, L2 4 ns, L3 15 ns, DRAM 90 ns (remote socket +50 ns), NVMe 4 KB read 50 to 100 µs, NIC plus DMA about 1 µs per side |
| Datacenter network | `net.switch.tor`, `net.switch.leaf`, `net.switch.spine` | switch segment; fluid hop cost | cut-through 250 to 700 ns per hop; ports 25 to 400 Gbps; buffer; oversubscription |
| GPU fabric | `hw.gpu.h100`, `net.nvswitch`, `net.ib.ndr` | collective model | HBM 3,350 GB/s, 80 GB; NVLink 900 GB/s total; PCIe 5.0 x16 63 GB/s per direction; 400 Gb/s per port, 130 to 240 ns per switch hop |
| Planet | `geo.city`, `geo.landing`, `geo.ground`, `geo.sat`, `geo.tower` | path lab geometry | fiber 4.9 µs per km; air and vacuum 3.34 µs per km; low orbit 550 km (480 km shells from 2026); laser links up to 200 Gbps |

Price table anchors (`2026-10`, fictional "Cogore Cloud" list prices calibrated to 2026 market medians): shared 2 vCPU / 8 GB box 16 USD/mo; dedicated 2 vCPU / 8 GB 45 USD/mo; L4 GPU box 520 USD/mo; H100 GPU box 1,900 USD/mo; origin egress 0.06 USD/GB; CDN egress 0.01 USD/GB; object storage 0.015 USD/GB-mo, cold 0.004 USD/GB-mo; managed queue 0.40 USD per million requests; LLM API small model 0.10 USD and large model 3 USD per million input tokens (output 4x). Version every change.

## Appendix D. End of the parts
