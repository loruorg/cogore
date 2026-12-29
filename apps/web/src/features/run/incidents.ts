export const actions = {
  swap: 8,
  balance: 14,
  cache: 12,
  reroute: 18,
  defer: 6,
  rollback: 22,
  filter: 16,
  isolate: 28,
  cursor: 18,
  evaluate: 12,
  store: 16,
  writer: 10,
  retry: 8,
  wait: 0,
} as const;
export type Action = keyof typeof actions;
export const groups = {
  rank: ["swap", "balance", "cache"],
  tail: ["reroute", "defer", "swap"],
  norm: ["rollback", "filter", "isolate"],
  gap: ["cursor", "isolate", "evaluate"],
  save: ["store", "writer", "swap"],
  drop: ["swap", "reroute", "retry"],
} as const;
export type Signal = keyof typeof groups;

const lessons = {
  sync: "stragglers-and-synchronization",
  ops: "operate-a-run",
  loss: "loss-spikes-and-divergence",
  corruption: "silent-data-corruption",
  saves: "distributed-checkpoints",
  failure: "goodput-and-failure-math",
} as const;
type Fault = {
  signal: Signal;
  repair: Action;
  lesson: keyof typeof lessons;
  readings: readonly [number, number, number];
  // Useful speed in tenths while an unresolved alarm is in effect.
  speed: number;
};
export const faults = {
  thermal: { signal: "rank", repair: "swap", lesson: "sync", readings: [94, 1, 0], speed: 5 },
  packing: { signal: "rank", repair: "balance", lesson: "sync", readings: [62, 2, 0], speed: 5 },
  read: { signal: "rank", repair: "cache", lesson: "ops", readings: [49, 1, 810], speed: 5 },
  link: { signal: "tail", repair: "reroute", lesson: "sync", readings: [310, 0, 24], speed: 6 },
  logger: { signal: "tail", repair: "defer", lesson: "sync", readings: [0, 740, 24], speed: 6 },
  jitter: { signal: "tail", repair: "wait", lesson: "sync", readings: [0, 0, 1], speed: 10 },
  unstable: { signal: "norm", repair: "rollback", lesson: "loss", readings: [8, 8, 8], speed: 0 },
  mask: { signal: "norm", repair: "filter", lesson: "loss", readings: [0, 1, 1], speed: 0 },
  rare: { signal: "norm", repair: "wait", lesson: "loss", readings: [8, 1, 1], speed: 10 },
  repeat: { signal: "gap", repair: "cursor", lesson: "ops", readings: [98, 0, 18], speed: 0 },
  alu: { signal: "gap", repair: "isolate", lesson: "corruption", readings: [0, 3, 18], speed: 0 },
  drift: { signal: "gap", repair: "wait", lesson: "ops", readings: [0, 0, 0], speed: 10 },
  quota: { signal: "save", repair: "store", lesson: "saves", readings: [100, 0, 7], speed: 6 },
  writer: { signal: "save", repair: "writer", lesson: "saves", readings: [1, 3, 7], speed: 6 },
  verify: { signal: "save", repair: "wait", lesson: "saves", readings: [0, 0, 2], speed: 10 },
  board: { signal: "drop", repair: "swap", lesson: "failure", readings: [2, 1, 0], speed: 0 },
  leaf: { signal: "drop", repair: "reroute", lesson: "sync", readings: [0, 8, 42], speed: 0 },
  preempt: { signal: "drop", repair: "retry", lesson: "ops", readings: [0, 1, 0], speed: 0 },
} as const satisfies Record<string, Fault>;
export type Cause = keyof typeof faults;
export const causes = Object.keys(faults) as Cause[];
export const signals = Object.keys(groups) as Signal[];

export type Evidence = {
  signal: Signal;
  node: number;
  repeat: boolean;
  readings: readonly [number, number, number];
  options: readonly Action[];
};
export function evidence(cause: Cause, node: number, repeat: boolean, rotation: number): Evidence {
  const { signal, readings } = faults[cause];
  const options: Action[] = [...groups[signal], "wait"];
  return {
    signal,
    readings,
    node,
    repeat,
    options: options.slice(rotation).concat(options.slice(0, rotation)),
  };
}
export const lessonOf = (cause: Cause) => lessons[faults[cause].lesson];
export function cost(action: Action, ready: number) {
  const needsNode = action === "isolate" || action === "swap";
  return actions[action] + (needsNode && ready === 0 ? 90 : 0);
}
