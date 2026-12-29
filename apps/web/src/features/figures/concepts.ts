import type { FigureKind } from "@cogore/figures";
import type { FigureRef } from "./texts";

/**
 * The figure on each concept page (`/learn/{id}`), by taxonomy concept. A sub-concept uses
 * the figure of its parent. A concept that no figure teaches has no entry.
 */
export const CONCEPT_FIGURES: Readonly<Partial<Record<string, FigureKind>>> = {
  capacity: "one-machine",
  concurrency: "one-machine",
  caching: "caching",
  "load-balancing": "many-machines",
  queueing: "queues",
  "async-work": "queues",
  backpressure: "valve",
  availability: "failure",
  "failure-domains": "datacenter",
  replication: "copies",
  partitioning: "ring",
  consistency: "quorum",
  retries: "retries",
  authentication: "bucket",
  idempotency: "dedupe",
  delivery: "dedupe",
  bandwidth: "link",
  freshness: "ttl",
  propagation: "planet",
  "data-placement": "planet",
  "memory-hierarchy": "chip",
  latency: "tail",
  deadlines: "timeout",
  coordination: "lease",
  transactions: "outbox",
  indexing: "lookup",
  storage: "disk",
  recovery: "restore",
  observability: "probes",
  deployment: "canary",
  transport: "streams",
  cost: "bill",
  "data-models": "docs",
  authorization: "approval",
  cryptography: "envelope",
  "trust-boundaries": "reader",
  "data-pipelines": "batch",
  "model-quality": "skew",
  inference: "decode",
  "distributed-compute": "embed",
};

/**
 * Concept figures that also show in the brief of a level whose first concept is theirs. Their
 * Estimate, Choose and Order briefs show no readout values (`BriefFigure`).
 */
export const BRIEF_CONCEPT_FIGURES: ReadonlySet<FigureKind> = new Set<FigureKind>([
  "tail",
  "timeout",
  "lease",
  "outbox",
  "lookup",
  "disk",
  "restore",
  "probes",
  "canary",
  "streams",
  "bill",
  "docs",
  "approval",
  "envelope",
  "reader",
  "batch",
  "skew",
  "decode",
  "embed",
]);

/**
 * Sub-concepts with a figure state of their own: a data set of a round 4 kind (the set ID is
 * the sub-concept ID). Other sub-concepts show the figure of their parent.
 */
export const SUB_FIGURES: Readonly<Partial<Record<string, FigureKind>>> = {
  "cache-key-normalization": "hitpath",
  "negative-caching": "hitpath",
  "scan-resistant-eviction": "hitpath",
  "semantic-cache": "hitpath",
  "when-a-cache-does-not-help": "hitpath",
  "shared-and-private-split": "hitpath",
  "edge-offload": "hitpath",
  "prefix-cache": "hitpath",
  "request-coalescing": "hitpath",
  "shard-key-choice": "spread",
  "hot-key-copies": "spread",
  "least-connections": "spread",
  "cell-architecture": "spread",
  "sharded-counter": "spread",
  "coin-or-account-model": "spread",
  "parallel-fan-out": "hops",
  "n-plus-one-queries": "hops",
  "service-boundary-cost": "hops",
  "connection-reuse": "hops",
  "zero-rtt-early-data": "hops",
  "health-check-failover": "detect",
  "warm-standby-region": "detect",
  "anycast-failover": "detect",
  "serve-stale": "detect",
  "graceful-degradation": "detect",
  "backlog-drain-rate": "drain",
  "bounded-queue": "drain",
  "dead-letter-queue": "drain",
  "visibility-timeout": "drain",
  "connection-pooling": "pool",
  bulkheads: "pool",
  "sandboxed-code-execution": "pool",
};

/** The figure kind of a concept page, or null. */
export function conceptFigure(id: string, parent?: string | null): FigureKind | null {
  return SUB_FIGURES[id] ?? CONCEPT_FIGURES[parent ?? id] ?? null;
}

/** The figure of a concept page with its data set, or null. */
export function conceptRef(id: string, parent?: string | null): FigureRef | null {
  const own = SUB_FIGURES[id];
  if (own) return { kind: own, set: id };
  const kind = CONCEPT_FIGURES[parent ?? id];
  return kind ? { kind } : null;
}

/**
 * Comparison pages (`/vs/{id}`) whose two sides are the two modes of one data set: the page
 * shows that figure twice, side A in mode `a` and side B in mode `b`.
 */
export const VS_SETS: Readonly<
  Partial<Record<string, { kind: FigureKind; set: string; a: number; b: number }>>
> = {
  "account-model-vs-coin-model": { kind: "spread", set: "coin-or-account-model", a: 0, b: 1 },
  "date-shard-key-vs-hash-shard-key": { kind: "spread", set: "shard-key-choice", a: 1, b: 2 },
  "round-robin-vs-least-connections": { kind: "spread", set: "least-connections", a: 0, b: 1 },
  "shared-fleet-vs-cells": { kind: "spread", set: "cell-architecture", a: 0, b: 1 },
  "direct-origin-vs-cdn": { kind: "hitpath", set: "edge-offload", a: 0, b: 1 },
  "lru-vs-lfu": { kind: "hitpath", set: "scan-resistant-eviction", a: 0, b: 1 },
  "no-coalescing-vs-request-coalescing": { kind: "hitpath", set: "request-coalescing", a: 0, b: 1 },
  "no-prefix-cache-vs-prefix-cache": { kind: "hitpath", set: "prefix-cache", a: 0, b: 1 },
  "n-plus-one-vs-batched-calls": { kind: "hops", set: "n-plus-one-queries", a: 0, b: 1 },
  "monolith-vs-microservices": { kind: "hops", set: "service-boundary-cost", a: 0, b: 1 },
  "geodns-vs-anycast": { kind: "detect", set: "anycast-failover", a: 0, b: 1 },
  "strict-expiry-vs-stale-while-revalidate": { kind: "detect", set: "serve-stale", a: 0, b: 1 },
};

/**
 * The figures of a comparison page: one data set in its two modes, else the figures of the
 * page's concepts (two different kinds at most).
 */
export function vsRefs(id: string, concepts: readonly string[]): FigureRef[] {
  const pair = VS_SETS[id];
  if (pair)
    return [
      { kind: pair.kind, set: pair.set, mode: pair.a },
      { kind: pair.kind, set: pair.set, mode: pair.b },
    ];
  const refs: FigureRef[] = [];
  for (const concept of concepts) {
    const ref = conceptRef(concept);
    if (ref && !refs.some((known) => known.kind === ref.kind)) refs.push(ref);
  }
  return refs.slice(0, 2);
}
