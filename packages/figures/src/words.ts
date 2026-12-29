import type { FigureKind } from "./figure";

/**
 * Extra words a figure's live readout needs, beyond its title, hint, readout, alt and control.
 * Each is the key `figures.<kind>.<word>`. Plain data, safe for client bundles.
 */
export const FIGURE_WORDS: Partial<Record<FigureKind, readonly string[]>> = {
  "one-machine": ["over"],
  "many-machines": ["over"],
  planet: ["land-fiber", "land-microwave", "sea-fiber", "sea-laser"],
  rack: ["off", "tripped"],
  chip: ["l1", "l2", "l3", "dram", "nvme"],
  datacenter: ["one-rack", "one-row", "two-rows", "served", "short", "none", "switch", "feed"],
  failed: ["overload", "full", "down", "cut", "link"],
  ring: ["ring", "modulo"],
  quorum: ["fresh", "stale"],
  retries: ["jitter", "nojitter"],
  link: ["fits", "over"],
  lease: ["on", "off", "rejected", "accepted"],
  outbox: ["on", "off"],
  lookup: ["on", "off", "pages", "rows"],
  disk: ["keep", "ship", "full", "holds"],
  batch: ["worker", "workers"],
  probes: ["one", "all", "none", "hidden", "found"],
  bill: ["node", "fast", "host", "hosts"],
  canary: ["on", "off"],
  approval: ["one", "separate", "run", "wait"],
  envelope: ["direct", "envelope"],
  reader: ["direct", "reader"],
  docs: ["tables", "documents", "place", "places"],
  skew: ["two", "feed"],
  embed: ["gpu", "gpus"],
  stages: ["load", "lab"],
  duel: ["m0", "m1", "m2", "a", "b", "draw"],
};

/**
 * The words of each data set (`figures.<kind>.<set>.<word>`), by kind and set: the names of
 * the modes the set switches between. Plain data, safe for client bundles.
 */
const two = ["m0", "m1"] as const;
const three = ["m0", "m1", "m2"] as const;

export const SET_WORDS: Partial<Record<FigureKind, Readonly<Record<string, readonly string[]>>>> = {
  hitpath: {
    "cache-key-normalization": two,
    "negative-caching": two,
    "scan-resistant-eviction": two,
    "semantic-cache": two,
    "when-a-cache-does-not-help": two,
    "shared-and-private-split": two,
    "edge-offload": two,
    "prefix-cache": two,
    "request-coalescing": two,
  },
  spread: {
    "shard-key-choice": three,
    "hot-key-copies": two,
    "least-connections": two,
    "cell-architecture": two,
    "sharded-counter": two,
    "coin-or-account-model": two,
  },
  hops: {
    "parallel-fan-out": two,
    "n-plus-one-queries": two,
    "service-boundary-cost": three,
    "connection-reuse": two,
    "zero-rtt-early-data": two,
  },
  detect: {
    "health-check-failover": two,
    "warm-standby-region": two,
    "anycast-failover": two,
    "serve-stale": two,
    "graceful-degradation": two,
  },
  drain: {
    "backlog-drain-rate": two,
    "bounded-queue": two,
    "dead-letter-queue": two,
    "visibility-timeout": two,
  },
  pool: {
    "connection-pooling": two,
    bulkheads: two,
    "sandboxed-code-execution": two,
  },
};
