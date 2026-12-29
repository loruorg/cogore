# Simulator

`Simulator::run` uses the same input, catalog, protocol table, network table, and price table on native Rust and WASM. No engine code reads a clock, a file, or a network socket. IDs select independent seeded random streams. Coordinates remain in the canonical input hash.

The fluid layer computes resource demand and queues. The sample layer walks the active routes. The cumulative latency histogram weights each sample by the number of requests it represents. This prevents a quiet period from having the same statistical weight as a traffic peak.

## Network rules

- A client has a population in `connections`. An HTTP/1 origin has at most six pool slots per client. A service has one connection pool. A pool slot stays busy for its request round trip, payload transfer, and any connection setup.
- An idle connection expires with probability `exp(-rate * idleSeconds / clients)`. `newConnectionRatio` sets a lower bound on fresh connections. Disabled keep-alive makes every connection fresh.
- The protocol table supplies setup round trips, headers, payload factors, and CPU factors. TLS adds one setup round trip for the TCP protocols that use TLS. Explicit QUIC resumption uses the table's resumed setup cost.
- TCP loss limits bandwidth with the Mathis estimate. A sampled request can lose any of its packets. Datagram loss fails that sample. Reliable transports add recovery time. This is a teaching model, not a packet emulator.
- Containing zones supply region and AZ placement. DNS routes use the original client's region. DNS lookup does not create an extra intercontinental data hop. Geographic DNS picks the nearest healthy target for each class. Ordinary DNS keeps a failed target until its health delay and TTL expire. Anycast does not wait for a DNS TTL.
- Source NIC bandwidth is shared by the byte rates on its outgoing links. Media clients stop a received stream. An SFU sends the stream to every other participant. A mesh sends one copy to every peer. The copies all consume uplink bandwidth.
- A push source uses `pollIntervalS / updateIntervalS` times the polling request rate. Persistent connections consume the protocol table's RAM per connection. Recipient fanout still generates one delivery per recipient.
- Compression at level `L` has a payload factor of `.25 + .75 * exp(-.35 * L)`. The service pays `20 * L` CPU milliseconds per response MB. These fixed teaching coefficients expose both bandwidth savings and CPU cost.
- `batchRequests` joins the configured fanout into one downstream call. A protocol CPU factor applies to the receiving service's work.

`Availability` is the completed request fraction. `SloTime` is the fraction of green ticks. Lab event spacing is not request latency. Labs use explicit anomaly and operation timing metrics; they reject request latency targets when no request latency samples exist.

## Cache and replica state

Cache state starts with the catalog's steady hit estimate. Age cohorts then expire and refill. A hot-key event expires its class and sets the hot share for its duration. Coalescing sends one fill and makes the other reads wait for that fill. Background refresh and write-back queues consume real downstream work. A cache failure loses only pending write-back work. Cache hits are counted once per completed client read, with request weights; an unused cache cannot raise the hit target. Origin egress is the response payload served by terminal origin parts, in decimal GB over the run.

An idle origin connection keeps its available bandwidth and has no queue delay. A CDN models separate edge locations. Local coalescing keeps one fill per location; a shield joins those fills before the origin. The fixed edge population remains part of the scenario when a player replaces the CDN. Ordinary cache replicas use a single owner for a hot key unless local copies are enabled.

An invalidation path uses `DB.changes → bus.in → cache.invalidate`. This control graph is separate from the request graph. Writes mark other caches stale. Control messages consume bus CPU and link bandwidth, then invalidate keys after their measured delay. A cut delays delivery. Direct writes to a cache do not make unrelated remote changes fresh. Bloom responses for missing keys save source work and consume filter RAM; they do not count as cache hits. Negative cached responses do count as hits.

A personalized traffic class fails a shared-cache correctness target when a cache hit can return another user's header. An upstream edge function can compose the private header outside the shared cache. The function still consumes its real CPU capacity.

Replica state keeps bounded write batches and applied sequence positions. Follower CPU can add apply lag. Sync and semi-sync writes wait for the required replicas; async writes can be acknowledged before followers apply them. Stale read and read-your-writes counters use key popularity and sequence gaps. The fluid read-your-writes counter is a conservative bound for one traffic class; the labs keep exact per-key histories.

`fail(part)` on a database with multiple replicas fails its primary and can promote a surviving member. `fail(zone)` stops the whole hosted part. A partition that names a database part puts its primary in a one-replica group and the remaining replicas in the other group. Quorum and fencing control which group can accept writes. The normal board does not yet place each internal replica in a separate host, rack, or zone. That correlated placement rule remains open. The consensus lab has an explicit node and link graph.

## Memory

Normal ticks update preallocated state and gauge buffers. Tests count allocations after start and check a 500-part, 1,500-link board against the 64 MB limit. A second case checks 499 caches with four traffic classes. These cases do not prove the limit for every replica and retry configuration. Stored gauges use a 16 MiB budget. Stored visuals use an 8 MiB budget and retain regularly spaced frames on long runs. Every live frame keeps the full display budget. A simulated hour or day still has one display frame, so it cannot generate hours of pulses at once. A scrub between stored frames replays the deterministic engine to the requested tick. A completed WASM run keeps this replay state even when its output has no saved timeline.

## Checks

Run `CARGO_BUILD_JOBS=4 cargo +stable test -p cogore-sim --tests`. Run `COGORE_RUST_TOOLCHAIN=stable node packages/sim/test-wasm.mjs` after a matching WASM build. The second check compares complete reports and hashes, then checks live cut, heal, scrub, and lab replay calls.

The engine is still under construction. Some retry controls, mixed request and control buses, replica placement, other domain correctness rules, the full golden corpus, and the final performance limits need further work. Unsupported metrics return an error instead of an invented zero.

## Browser modules

The default `ext` feature holds the rarely used level blocks: LLM, voice, chain, client, e2e, stream, alerts and probes, deploys and config changes, corruption, bot checks, sessions, lake tables and top-K, ids and claims, quality labels, sagas, retention, named destinations, survive waves, worker isolation, replica timing and region round trips (`src/ext.rs`). Native hosts keep it. The core browser module (`packages/sim/wasm`) is built without it: it has no codec and no engine code for these blocks, and it rejects such a level at load with "This level needs the extended simulator module." The extended module (`packages/sim/wasm/ext`) is the same host with the feature. The worker picks one module per level from the level spec (`packages/sim/src/ext-blocks.ts`); the WASM test checks that rule against the core module on every content level. Board facts such as route rules, deep health checks, mTLS and grants stay in core.

The core module is still above the 350 KB gzip and 280 KB Brotli limits.

Storage work uses explicit units. `diskMbS` and `compactionMbS` are decimal MB/s;
`restoreMbps` and link bandwidth are megabits/s. Query scans charge discarded
rows to CPU and disk. A hash partition does not split one hot key. A sharded
counter uses its configured aggregation interval before its value is current.

Backup state retains only completed snapshots and WAL prefixes. A snapshot
covers its start position. A simulated data loss must transfer the saved bytes
back over the backup path before reads recover. Foreground work has priority
on the shared disk and NIC. Initial copies and restores are billed once.

Log recovery first transfers the complete saved snapshot, then applies the
remaining initial entries and live appends in order. Snapshot install uses a
sequential-copy model of 1 GB per CPU-second. Entry application uses the fixed
`replayPerVcpu` measurement. Both stages use disk and link capacity. A failed
consumer loses volatile recovery progress; a durable log keeps its entries.
A replay target also requires completed initial recovery.

Time-series retention charges the 16-byte metadata record plus each value to
storage and append I/O. Downsampling has a CPU and disk budget. Points remain
raw until that work finishes. Constant and short rate histories are exact.
The 64-span long-history model can smooth a window boundary and reports an
error bound. Its full accuracy and worst-case memory gates remain open.

An optional traffic `dataset` joins reader and writer classes. When it is absent,
the class ID is the dataset ID. Equal key counts do not join datasets. Explicit
`changes` paths carry ordered source commits to cache invalidation and search
apply ports. Source commits, transfers, CPU completion, and search publication
are separate steps. WAL or an outbox keeps pending changes through an outage.
A lost best-effort write leaves a sequence gap until missing work or a full
repair arrives. Deletion applies only to its named source and dataset.

The derived-store fluid model uses a uniform-key write law and exact distinct
delete counts. Its 64-batch queues conserve work and report a timing bound for
merged histories. This adapter currently permits one authoritative database
per dataset. Automatic full cache reload repair, arbitrary live topology edits
with pending changes, and the long-history accuracy gate need further work.

Queue state keeps accepted job ranges until acknowledgment or a retained dead letter. Visibility expiry creates another physical attempt with the same job range. Idempotency removes a repeated effect; it does not remove the CPU or network work. The adapter limits both leased prefetch and physical worker slots. Fixed initial jobs enter the first queue reached from the class source and remain required when the board changes. A missing path cannot discard that workload. Delayed jobs have a measured no-early-delivery limit.

Queue completion time and peak queue lag use seconds and honor the selected traffic class. Lag is the age of the oldest outstanding source job. Queue storage uses payload plus 64 bytes per pending job; RAM includes 64 bytes of metadata per pending job and the payload of active attempts. Broker admission and delivery both use its CPU and disk capacity. Consumer attempts use downstream CPU, disk, pool, provider quota, and network capacity. Remote RPM/TPM quotas apply once to an account; additional virtual CPUs cannot multiply them. Self-hosted queues have a compute bill; only managed queues have the request fee. Fixed initial work is charged once, not extrapolated to a recurring monthly arrival rate.

The queue uses 64 ready, active, and exhausted cohorts and 1024 completed ranges. Adjacent ready ranges may merge only when every gap has already completed; a merge delays release and never sends work early. The state exposes the accumulated delay bound. It rejects a design that exceeds independent range capacity. Dense mixed histories, all-board memory limits, and timing-error bounds remain open accuracy gates.

Priority with fair scheduling gives each active class a weight of `priority + 1`. Strict priority serves only the highest active priority. Fair scheduling without priority gives equal active shares. With neither control, pending job counts set the shares. Physical worker and prefetch limits apply after this split. Backpressure rejects a publisher promptly when the real buffer is full. Without backpressure, the rejected publisher waits for its request timeout. Accepted work remains separate from rejected requests.

Named destinations create one required effect at each named sink. A publisher keeps a separate durable queue per destination. A competing work queue divides one copy among its consumers and cannot satisfy a broadcast requirement. Subscriber faults keep separate progress. The adapter selects actual board paths, shares CPU and NIC capacity, and preserves pending work across a capacity checkpoint. More than one independent ingress broker for one class, arbitrary route selection among redundant paths, and the full memory bound still need work.

Log groups have separate cursors and physical completion counts. A failed group does not stop another group. Only partition owners add consumer capacity. Expired retained data advances a cursor as loss, not as completed consumer work. Read attempts, including failed applies, use log and consumer resources. The current log path adapter requires terminal consumers and equal replica counts across groups. Its bounded mixed-history accuracy gate remains open.

A saga records each completed forward action. A terminal failure starts real compensation requests in reverse order. Missing compensation paths fail a visible limit. Each request consumes its path CPU, disk, network, and worker slots; its link delay affects completion time. Checkpoints preserve the journal and active claims. The current path adapter makes a failed action terminal. Per-action retry/backoff, continuing remote effects after a controller crash, and exact recurring versus initial action billing need further work. The isolated saga state separately tests lost replies and durable restart behavior.

`link_latency` adds the specified milliseconds to a connection for its duration. Overlapping events add together. Injected events validate against the current board, remain in replay, and enter the run hash. Expiry restores the base latency.

## Quality labels

A traffic class with `labels` gets recall, precision, accuracy, quality, false positive rate, budget loss and detection time. A class with no labels keeps every result. The sample walk records the visited parts; `quality.rs` turns the path into expected outcomes with no random draw. A cache hit uses the stages of its fill path. Scorers (`ml.model.cpu`, `ml.model.gpu`) flag `1 - t^k` of positives and `(1 - t)^k` of negatives, with `k = 1 / (1 - skill)`. Drift shifts, the drift monitor, a linked trainer, exploration and point-in-time features change the skill. A vector index finds the item with a recall from its search width; a semantic cache hit can return the answer to another question. Only completed requests count. The module comment in `src/quality.rs` lists each law.

## Link lock

`limits.linkLock` locks link latency, bandwidth or medium on given links, and optionally keeps added links automatic. A violation is a board limit (`sim.limit.fixedConnection`).

`SimOptions.sandbox` defaults to false. A sandbox validates traffic sources and event references against the current board, permits no targets, and keeps the original empty given board for part and edit limits. It retains numeric and canonical checks. Sandbox reports award no stars and cannot pass verification for a ranked submission.
