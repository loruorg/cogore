# Discrete labs

`labs::run(spec, seed, events)` returns a typed `LabResult`. It has no I/O, wall clock, or shared random stream. `labs::Replay` advances through the state after each model action. `labs::metric` returns only metrics that the lab measures.

Event and write times use seconds. Trace times, clock skew, heartbeats, and election ranges use milliseconds. A logical link ID is the sorted pair of node IDs joined by `->`. Map board link IDs to these endpoint IDs before passing Cut or Heal events.

The transaction model stores committed row versions and private writes. It supports dirty reads, statement snapshots, transaction snapshots, row locks, atomic Add, and compare-and-set. Serializable mode aborts on dangerous read/write structures. It keeps aborted transactions out of later conflict checks. This follows the SSI dependency model in the [PostgreSQL implementation notes](https://wiki.postgresql.org/wiki/Serializable). A blocked partial schedule stays incomplete. A lock cycle aborts one participant. A replay read shows the value observed at that step.

The consensus model uses delayed RequestVote, AppendEntries, and reply messages. It persists terms, votes, and logs through node failure. Candidates must have a log that is at least as current as the voter's log. Leaders commit a current-term entry only after a majority has stored it. A new leader adds a no-op entry. These checks follow the [Raft paper](https://raft.github.io/raft.pdf).

Client writes start after two maximum election intervals. With failure events, their spacing covers the event period. A client retries a pending write through known leader endpoints. A stale leader can make an external write when fencing is off; its log still needs a majority to commit. Fencing rejects that external write after a newer leader obtains a term. Split votes are measured; they do not by themselves fail a completed run.

The clock model exchanges causal context when nodes can communicate. Physical last-write-wins can discard a causally newer value when clocks differ. Version vectors retain concurrent siblings. Hybrid logical clocks combine physical time and a logical counter, as described in the [CockroachDB clock notes](https://www.cockroachlabs.com/glossary/distributed-db/hybrid-logical-clock-hlc-timestamps/). They preserve causal order after message delivery. They do not replace version vectors for concurrent writes during a partition.

A vector result can report a conflict and still pass when it preserves both values. Lost writes fail the clock lab. An incomplete transaction schedule or uncommitted Raft input keeps `complete` false. The main simulator also applies the authored targets and board limits.

Tests cover all five transaction anomalies, atomic operations, locks, deadlocks, three-transaction SSI cycles, deterministic replay, majority loss, leader failure, split votes, partitions, fencing, and skewed clocks. Generated Raft tests check one vote and one leader per term and unchanged committed log prefixes.
