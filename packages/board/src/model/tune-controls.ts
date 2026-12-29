import type { BoardSnapshot, LevelSpec, TuneConnectionField, TuneControls } from "@cogore/schema";
import { type CatalogDefaults, canonicalizeBoard } from "../canonical";
import type { Catalog } from "./catalog";
import { propertyDefaults } from "./catalog";

export type TuneLevel = Pick<LevelSpec, "type" | "given" | "tuneControls" | "replicationTiming"> &
  Partial<Pick<LevelSpec, "lab" | "limits" | "traffic">>;
export function ownEntry<T>(
  record: Readonly<Record<string, T>> | undefined,
  id: string,
): T | undefined {
  return record && Object.hasOwn(record, id) ? record[id] : undefined;
}
export const FIXED_TUNE_SETTING = "This setting is fixed for this level.";
export const TUNE_LINK_FIELDS: readonly TuneConnectionField[] = [
  "tls",
  "timeoutMs",
  "retries",
  "backoff.kind",
  "backoff.baseMs",
  "backoff.maxMs",
  "jitter",
  "pool.maxConnections",
  "pool.idleTimeoutMs",
  "pool.keepAlive",
  "cut",
];
export function linkField(link: object, field: string): unknown {
  return field
    .split(".")
    .reduce<unknown>(
      (value, key) =>
        value && typeof value === "object" ? (value as Record<string, unknown>)[key] : undefined,
      link,
    );
}
const equal = (left: unknown, right: unknown) => JSON.stringify(left) === JSON.stringify(right);

/** Match the native policy on canonical settings, including catalog defaults. */
export function tuneControlViolations(
  policy: TuneControls,
  given: BoardSnapshot,
  board: BoardSnapshot,
  defaults: CatalogDefaults,
): string[] {
  const old = canonicalizeBoard(given, defaults),
    next = canonicalizeBoard(board, defaults);
  const changed = new Set<string>();
  for (const part of old.parts) {
    const candidate = next.parts.find((item) => item.id === part.id);
    const allowed = ownEntry(policy.parts, part.id) ?? [];
    if (
      !candidate ||
      [...new Set([...Object.keys(part.props), ...Object.keys(candidate.props)])].some(
        (key) => !allowed.includes(key) && !equal(part.props[key], candidate.props[key]),
      )
    )
      changed.add(part.id);
  }
  for (const zone of old.zones) {
    const candidate = next.zones.find((item) => item.id === zone.id);
    if (!candidate || !equal(zone.props, candidate.props)) changed.add(zone.id);
  }
  for (const link of old.connections) {
    const candidate = next.connections.find((item) => item.id === link.id);
    if (!candidate) {
      changed.add(link.id);
      continue;
    }
    const restored = structuredClone(candidate);
    for (const field of ownEntry(policy.connections, link.id) ?? []) {
      const keys = field.split(".");
      const parent =
        keys.length === 2
          ? (restored as unknown as Record<string, Record<string, unknown>>)[keys[0] ?? ""]
          : (restored as unknown as Record<string, unknown>);
      if (parent) parent[keys.at(-1) ?? ""] = linkField(link, field);
    }
    if (!equal(link, restored)) changed.add(link.id);
  }
  return [...changed].sort();
}
export function catalogDefaults(catalog: Catalog): CatalogDefaults {
  return Object.fromEntries(
    [...catalog].map(([id, spec]) => [id, propertyDefaults(spec)]),
  ) as CatalogDefaults;
}

/** Tune topology stays fixed even when the optional control list is absent. */
export function tuneTopologyValid(input: BoardSnapshot, current: BoardSnapshot): boolean {
  const given = canonicalizeBoard(input),
    board = canonicalizeBoard(current);
  return (
    given.parts.length === board.parts.length &&
    given.zones.length === board.zones.length &&
    given.connections.length === board.connections.length &&
    given.parts.every((old) =>
      board.parts.some(
        (part) => part.id === old.id && part.type === old.type && part.parent === old.parent,
      ),
    ) &&
    given.zones.every((old) =>
      board.zones.some(
        (zone) => zone.id === old.id && zone.type === old.type && zone.parent === old.parent,
      ),
    ) &&
    given.connections.every((old) =>
      board.connections.some(
        (link) =>
          link.id === old.id &&
          ["from", "to", "protocol", "dir", "latency", "bandwidth", "loss"].every((field) =>
            equal(linkField(link, field), linkField(old, field)),
          ),
      ),
    )
  );
}

/** Fixed timing facts cannot be assigned to a replacement population. */
export function replicaTimingViolations(
  level: TuneLevel,
  board: BoardSnapshot,
  defaults: CatalogDefaults,
): string[] {
  if (!level.replicationTiming || Object.keys(level.replicationTiming).length === 0) return [];
  const given = canonicalizeBoard(level.given, defaults),
    current = canonicalizeBoard(board, defaults);
  return Object.keys(level.replicationTiming)
    .filter((id) => {
      const old = given.parts.find((part) => part.id === id),
        next = current.parts.find((part) => part.id === id);
      return !old || !next || old.type !== next.type || old.props.replicas !== next.props.replicas;
    })
    .sort();
}
