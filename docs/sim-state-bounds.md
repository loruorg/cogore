# Simulator state bounds

The queue keeps exact job ranges, finish times, success fractions, and visibility leases. Each range list starts with 64 records and can borrow a 1,024-record buffer from a shared pool. The pool has twice the logical queue count, bounded to 8–128 large buffers. All physical flights share one graph arena. Each flight is 88 bytes; its slot is 96 bytes with list links. The arena reserves `clamp(logicalQueueCount × 40, 4096, 65536)` slots, or zero when no queue exists. Construction allocates all storage.

A retired slot returns to the graph pool. If a reserve is full, the engine returns an explicit error before it removes ready work. It does not merge distinct finish times, remove accepted work, or change traffic. Graph copies use one new pool and keep each queue's insertion order. The local mass-fold cache keeps the exact original addition order. It resets on time changes, release, redelivery, and both completion and visibility ties. It is not retained replay state.

The full mixed demand input has 500 parts, 1,500 links, four classes, 996 logical queues, and 5,000 ticks. The old 31,872-slot reserve failed at tick 4,595. A separate 65,536-slot diagnostic completed the unchanged input with 35,100 live flights and a peak of 35,101. The new production rule reserves 39,840 slots for this graph: 4,739 slots above that peak, or 13.5%. Its native slot and header storage is 3,824,712 bytes, 764,928 bytes more than before. Platform lock storage is separate. The input SHA256 is `69a1443dbe6b7cf70dcb85b4284a2f9d6160108adfe195917db949a4bdc9f939`.

The diagnostic took 1,434.970 seconds with other local work active. It proves exact capacity demand, not acceptable runtime or host memory. The 64,000,000-byte gate must include the engine, input/output data, replay buffers, IndexedDB clone bytes, scratch storage, and all three transfer buffers. It remains open. Prior native-only measurements and 64 MiB checks do not prove this decimal full-host limit.

Cache, replication, retention, derived-data, and log histories have separate bounded fluid histories. Some long mixed-rate histories merge old spans. Their conservation tests do not prove every timing or accuracy bound. Those accuracy gates remain open; do not treat the exact queue-range result as proof for the fluid histories.

## Read-quorum work

The grouped replica model now charges R read attempts for each admitted logical read. A reachable selected replica consumes one read's CPU, disk I/O, and worker occupancy. A missing replica produces no reply or read CPU work. The state records attempt/reply counts and request/response payload bytes for each tick. A read completes only after all R selected replies arrive; its sampled service delay is the Rth successful reply. Reply order cannot change that result.

The original board request covers the coordinator's local read. Extra copies use the allocated group's NIC capacity. Each real internal request and response counts once in bandwidth; each live NIC endpoint counts in the NIC capacity budget. A failed destination has no receive or response work. The model adds payload serialization time on the allocated per-replica NIC. It does not create a new board link, part, or bill. Background backup work uses the NIC budget left after these copies.

Reads share the reachable replica group. R greater than one cannot use CPU, disk, or NIC capacity from the other side of a partition. Explicit replica placement and inter-replica propagation RTT remain open; the detailed replica network stays in the lab. This grouped law does not prove every placement or mixed partition workload.

Nine tests cover count and byte conservation, missing replies, reply order, CPU and NIC saturation, shared traffic classes, recovery, and a replica/failure/partition grid. The maximum 500-part, 1,500-link, four-class database board has a separate allocation test. The frozen density artifact does not contain this later source change.

## Authored replica application timing

The optional authored `replicationTiming` map supplies one delay in seconds per stable replica index. The current primary applies locally. Its indexed delay has no effect while it is primary; after failover that value applies when the old primary is a follower. Followers retain their indices across failover. A new setting copies into a preallocated array before the first tick. It cannot change after admission starts.

The delay sets when a follower can apply a source prefix. Existing follower CPU capacity still limits application. A write acknowledgment uses the actual Wth applied prefix. A read uses the existing conservative R-replica version rule. Thus symmetric replicas can safely serve a trace even without the general intersection bound. An asymmetric trace must measure the lagging prefix: with three replicas at 0.05, 0.05, and 0.15 seconds, R=1/W=2 has stale reads and R=2/W=2 has none. No failure or stale result is inserted only to enforce a formula.

Twelve read laws cover this timing, the exact uniform-key stale count, local primary work, failover indices, timing bounds, read work, shared capacity, and failures. All 29 prior cache/replication state laws pass. The four-class maximum board with 499 timed database groups uses 46,163,850 bytes at peak and zero steady tick allocations. This remains one model mix, not the full memory gate.

The independent policy tests cover native run, WASM host setBoard/run, live and binary replay, invalid-to-valid board reset, sandbox mode, rejected Tune checkpoints, invalid Survive windows, and old-field omission. A separate 259-case candidate passes native/WASM report and hash comparison; every prior 254-case hash remains unchanged. Public artifacts need a coordinated handoff before they can use these source changes.
