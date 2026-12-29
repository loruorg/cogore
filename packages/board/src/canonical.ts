import type { BoardSnapshot } from "@cogore/schema";
import { assertRegion, connectionPhysics } from "./physics";
import { assertCoordinates, assertPlacement } from "./placement";

type Part = BoardSnapshot["parts"][number];
type Zone = BoardSnapshot["zones"][number];
type Connection = BoardSnapshot["connections"][number];
type Properties = Part["props"];

export type CatalogDefaults = Readonly<Record<string, Readonly<Properties>>>;

export function isValidBoardId(value: unknown): value is string {
  return (
    typeof value === "string" &&
    value.length >= 1 &&
    value.length <= 32 &&
    !/[^A-Za-z0-9_-]/.test(value)
  );
}

export function assertBoardId(value: unknown): asserts value is string {
  if (!isValidBoardId(value)) {
    throw new TypeError("Board IDs need 1 to 32 ASCII letters, digits, underscores, or hyphens.");
  }
}

function checkIds(input: BoardSnapshot): void {
  const ids = new Set<string>();
  for (const item of [
    ...(input.parts ?? []),
    ...(input.zones ?? []),
    ...(input.connections ?? []),
  ]) {
    assertBoardId(item.id);
    if (ids.has(item.id)) throw new TypeError("Duplicate board ID.");
    ids.add(item.id);
  }
  for (const node of [...(input.parts ?? []), ...(input.zones ?? [])]) {
    if (node.parent != null) assertBoardId(node.parent);
  }
  for (const link of input.connections ?? []) {
    assertBoardId(link.from.node);
    assertBoardId(link.to.node);
  }
}

/** Match the Rust board contract. Do not use locale-dependent sorting. */
function compareIds(a: { id: string }, b: { id: string }): number {
  return compareText(a.id, b.id);
}

/** Rust strings sort by Unicode scalar value. JavaScript defaults to UTF-16 units. */
function compareText(a: string, b: string): number {
  const left = Array.from(a, (letter) => letter.codePointAt(0) ?? 0);
  const right = Array.from(b, (letter) => letter.codePointAt(0) ?? 0);
  for (let i = 0; i < Math.min(left.length, right.length); i++) {
    const difference = (left[i] ?? 0) - (right[i] ?? 0);
    if (difference !== 0) return difference;
  }
  return left.length - right.length;
}

export function roundCanonical(value: number): number {
  if (!Number.isFinite(value) || Math.abs(value) > 1e12) {
    throw new TypeError("Board numbers must be finite and at most 1e12 in magnitude.");
  }
  const rounded = Math.floor(value * 1_000_000 + 0.5) / 1_000_000;
  if (!Number.isFinite(rounded)) throw new RangeError("Board number is too large.");
  return rounded === 0 ? 0 : rounded;
}

function properties(input: Properties, defaults: Readonly<Properties> = {}): Properties {
  assertRegion(input);
  const merged = { ...defaults, ...input };
  assertRegion(merged);
  const entries: Array<[string, Properties[string]]> = [];
  for (const key of Object.keys(merged).sort(compareText)) {
    const value = merged[key];
    if (value !== undefined) {
      entries.push([
        key,
        typeof value === "number"
          ? roundCanonical(value)
          : Array.isArray(value)
            ? [...value]
            : value,
      ]);
    }
  }
  return Object.fromEntries(entries);
}

function part(input: Part, defaults: CatalogDefaults): Part {
  assertCoordinates(input.props ?? {});
  const props = properties(input.props ?? {}, defaults[input.type]);
  if (!Object.hasOwn(input.props ?? {}, "lat")) delete props.lat;
  if (!Object.hasOwn(input.props ?? {}, "lon")) delete props.lon;
  assertCoordinates(props);
  if (props.lon === 180) props.lon = -180;
  return {
    id: input.id,
    type: input.type,
    x: roundCanonical(input.x ?? 0),
    y: roundCanonical(input.y ?? 0),
    parent: input.parent ?? null,
    props,
    locked: input.locked ?? false,
  };
}

function zone(input: Zone): Zone {
  return {
    id: input.id,
    type: input.type,
    x: roundCanonical(input.x ?? 0),
    y: roundCanonical(input.y ?? 0),
    w: roundCanonical(input.w ?? 0),
    h: roundCanonical(input.h ?? 0),
    parent: input.parent ?? null,
    props: properties(input.props ?? {}),
    locked: input.locked ?? false,
  };
}

function connection(input: Connection): Connection {
  const physical = connectionPhysics(input);
  return {
    id: input.id,
    from: { node: input.from.node, port: input.from.port },
    to: { node: input.to.node, port: input.to.port },
    protocol: input.protocol,
    bandwidth: typeof input.bandwidth === "number" ? roundCanonical(input.bandwidth) : "auto",
    latency: typeof input.latency === "number" ? roundCanonical(input.latency) : "auto",
    ...physical,
    tls: input.tls ?? true,
    loss: roundCanonical(input.loss ?? 0),
    timeoutMs: roundCanonical(input.timeoutMs ?? 10_000),
    retries: input.retries ?? 0,
    backoff: {
      kind: input.backoff?.kind ?? "exponential",
      baseMs: roundCanonical(input.backoff?.baseMs ?? 100),
      maxMs: roundCanonical(input.backoff?.maxMs ?? 30_000),
    },
    jitter: roundCanonical(input.jitter ?? 0.2),
    pool: {
      maxConnections: input.pool?.maxConnections ?? 6,
      idleTimeoutMs: roundCanonical(input.pool?.idleTimeoutMs ?? 30_000),
      keepAlive: input.pool?.keepAlive ?? true,
    },
    dir: input.dir ?? "both",
    cut: input.cut ?? false,
    // Optional link facts stay out of the snapshot at their default.
    ...(input.mtls ? { mtls: true } : {}),
    ...(input.grant ? { grant: input.grant } : {}),
  };
}

/** Fill catalog defaults, sort stable ids, and round all simulation numbers. */
export function canonicalizeBoard(
  input: BoardSnapshot,
  defaults: CatalogDefaults = {},
): BoardSnapshot {
  checkIds(input);
  assertPlacement(input.parts ?? [], input.zones ?? []);
  return {
    schema: input.schema ?? 1,
    catalogVersion: input.catalogVersion ?? "1",
    priceTable: input.priceTable ?? "2026-10",
    parts: (input.parts ?? []).map((item) => part(item, defaults)).sort(compareIds),
    connections: (input.connections ?? []).map(connection).sort(compareIds),
    zones: (input.zones ?? []).map(zone).sort(compareIds),
  };
}

function canonicalJson(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonicalJson).join(",")}]`;
  if (value !== null && typeof value === "object") {
    return `{${Object.entries(value)
      .sort(([a], [b]) => compareText(a, b))
      .map(([key, item]) => `${JSON.stringify(key)}:${canonicalJson(item)}`)
      .join(",")}}`;
  }
  const encoded = JSON.stringify(value);
  if (encoded === undefined) throw new TypeError("Board values must be JSON values.");
  return encoded;
}

/** Rust must serialize a serde_json::Value to use the same sorted object keys. */
export function canonicalBoardJson(input: BoardSnapshot, defaults: CatalogDefaults = {}): string {
  return canonicalJson(canonicalizeBoard(input, defaults));
}
