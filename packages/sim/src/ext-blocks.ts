import type { Event, LevelSpec, TrafficClass } from "@cogore/schema";

const present = (value: unknown) => value !== undefined && value !== null;
const onClass = (test: (traffic: TrafficClass) => boolean) => (level: LevelSpec) =>
  (level.traffic?.classes ?? []).some(test);
const onEvent = (test: (event: Event) => boolean) => (level: LevelSpec) =>
  [
    ...(level.events ?? []),
    ...(level.survive?.waves ?? []).flatMap((wave) => wave.events ?? []),
  ].some(test);

/** Same names and order as `crates/sim/src/ext.rs`. */
const rules = [
  ["llm", onClass((traffic) => present(traffic.llm))],
  ["voice", onClass((traffic) => present(traffic.voice))],
  ["llm.tokens", (level: LevelSpec) => (level.limits?.billedItems ?? []).includes("llm.tokens")],
  ["chain", onClass((traffic) => present(traffic.chain))],
  ["e2e", onClass((traffic) => present(traffic.e2e))],
  ["client", onClass((traffic) => present(traffic.client))],
  ["stream", onClass((traffic) => present(traffic.stream))],
  ["monitoring", onClass((traffic) => present(traffic.monitoring))],
  ["automated", onClass((traffic) => traffic.automated === true)],
  ["sessions", onClass((traffic) => present(traffic.sessions))],
  ["table", onClass((traffic) => present(traffic.table))],
  ["topK", onClass((traffic) => present(traffic.topK))],
  ["ids", onClass((traffic) => present(traffic.ids))],
  ["claims", onClass((traffic) => present(traffic.claims))],
  ["labels", onClass((traffic) => present(traffic.labels))],
  ["saga", onClass((traffic) => present(traffic.saga))],
  ["retention", onClass((traffic) => present(traffic.retention))],
  ["destinations", onClass((traffic) => (traffic.destinations?.length ?? 0) > 0)],
  ["destination", onClass((traffic) => present(traffic.destination))],
  ["survive", (level: LevelSpec) => present(level.survive)],
  ["isolationRules", (level: LevelSpec) => (level.isolationRules?.length ?? 0) > 0],
  [
    "replicationTiming",
    (level: LevelSpec) => Object.keys(level.replicationTiming ?? {}).length > 0,
  ],
  ["regionRtt", (level: LevelSpec) => (level.regionRtt?.length ?? 0) > 0],
  ["deploy", onEvent((event) => event.kind === "deploy" || event.kind === "config_change")],
  ["corrupt", onEvent((event) => event.kind === "corrupt")],
] as const;

/** A level block that only the extended simulator module simulates. */
export type ExtBlock = (typeof rules)[number][0];

/**
 * The extended blocks of a level. The core module rejects such a level, so
 * the worker picks the module once, at load, from the level spec.
 */
export function extBlocks(level: LevelSpec): ExtBlock[] {
  return rules.filter(([, used]) => used(level)).map(([name]) => name);
}

export function needsExtModule(level: LevelSpec): boolean {
  return rules.some(([, used]) => used(level));
}
