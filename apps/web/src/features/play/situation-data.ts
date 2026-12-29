import { partCapacity as boardCapacity, type CapacityUnit, partSetting } from "@cogore/board";
import type {
  BoardSnapshot,
  CauseStep,
  CostLine,
  LevelSpec,
  PartSpec,
  PriceTable,
  Rate,
  TestReport,
} from "@cogore/schema";

/**
 * The situation of a level: the traffic, the part that limits flow and the bill.
 * Every value comes from the level data or the live check, never from hand text.
 */

type BoardParts = Pick<BoardSnapshot, "parts" | "zones">;
type Catalog = ReadonlyMap<string, PartSpec> | readonly PartSpec[];

const specOf = (catalog: Catalog, type: string): PartSpec | undefined =>
  Array.isArray(catalog)
    ? (catalog as readonly PartSpec[]).find((part) => part.id === type)
    : (catalog as ReadonlyMap<string, PartSpec>).get(type);

const numberProp = partSetting;
const flagProp = (
  props: Readonly<Record<string, unknown>>,
  key: string,
  spec: PartSpec | undefined,
): boolean => {
  const own = props[key];
  if (typeof own === "boolean") return own;
  const prop = spec?.props[key];
  return prop?.type === "boolean" ? prop.default : false;
};

/** The base rate and the highest rate of a traffic curve, in requests per second. */
export function ratePeak(rate: Rate): { base: number; peak: number } {
  if (rate.curve === "points" && rate.points.length > 0) {
    const peak = Math.max(...rate.points.map((point) => point.rate));
    return { base: rate.points[0]?.rate ?? rate.base, peak };
  }
  if (rate.curve === "flat") return { base: rate.base, peak: rate.base };
  return { base: rate.base, peak: rate.base * Math.max(1, rate.factor ?? 1) };
}

export interface TrafficRow {
  id: string;
  /** Requests per second at the start. */
  rate: number;
  /** The highest rate of the curve. */
  peak: number;
  /** Share of reads, 0 to 1. */
  readRatio: number;
}

/** The traffic classes, the primary class first. Survive waves raise the peak. */
export function trafficRows(level: Pick<LevelSpec, "traffic" | "survive">): TrafficRow[] {
  const surge = Math.max(1, ...(level.survive?.waves.map((wave) => wave.rateFactor) ?? []));
  const rows = level.traffic.classes.map((item) => {
    const { base, peak } = ratePeak(item.rate);
    return { id: item.id, rate: base, peak: peak * surge, readRatio: item.readRatio };
  });
  const primary = rows.findIndex((row) => row.id === level.traffic.primaryClass);
  if (primary > 0) rows.unshift(...rows.splice(primary, 1));
  return rows;
}

export type { CapacityUnit };
export interface Capacity {
  partId: string;
  type: string;
  /** Operations per second the part can serve at full CPU. */
  rate: number;
  unit: CapacityUnit;
  /** The CPU of the part, all replicas together. The rate assumes it. */
  vcpu: number;
}

/**
 * What one part can serve per second at full CPU. The board uses the same helper for its
 * load labels, so the mission card and the board never disagree.
 */
export function partCapacity(
  part: BoardSnapshot["parts"][number],
  spec: PartSpec | undefined,
  readRatio: number,
): Capacity | null {
  const props = part.props as Record<string, unknown>;
  const capacity = boardCapacity(spec, props, readRatio);
  if (!spec || !capacity) return null;
  const vcpu =
    partSetting(props, "vcpu", spec, spec.capacity.vcpu) *
    Math.max(1, partSetting(props, "replicas", spec, 1));
  return { partId: part.id, type: part.type, vcpu, ...capacity };
}

/** The part with the lowest capacity on the board, or null when no part has a plain rate. */
export function limitingPart(
  board: BoardParts,
  catalog: Catalog,
  readRatio: number,
): Capacity | null {
  let best: Capacity | null = null;
  for (const part of board.parts) {
    const capacity = partCapacity(part, specOf(catalog, part.type), readRatio);
    if (capacity && (!best || capacity.rate < best.rate)) best = capacity;
  }
  return best;
}

/** The first step of the live cause chain that names a part on the board. */
export function bottleneckStep(
  report: Pick<TestReport, "bottleneck"> | null,
  board: BoardParts,
): CauseStep | null {
  const ids = new Set(board.parts.map((part) => part.id));
  return (
    report?.bottleneck?.chain.find((step) => step.partId !== null && ids.has(step.partId)) ?? null
  );
}

/** Two significant digits, so a capacity reads as "about 3,300", not "3,333.33". */
export function roundRate(value: number): number {
  if (!(value > 0)) return 0;
  const digits = Math.max(0, Math.floor(Math.log10(value)) - 1);
  const unit = 10 ** digits;
  return Math.round(value / unit) * unit;
}

export interface HostSize {
  /** "vps", "ded" or another host kind from the price item id. */
  kind: string;
  vcpu: number;
  ramGb: number;
}

/** The kind and size of a host, from its zone settings and the price item id. */
export function hostSize(item: string, props: Readonly<Record<string, unknown>> = {}): HostSize {
  const match = /^host\.([a-z]+)\.(\d+(?:\.\d+)?)-(\d+(?:\.\d+)?)$/.exec(item);
  const kind = /^host\.([a-z]+)/.exec(item)?.[1] ?? "vps";
  const vcpu = typeof props.vcpu === "number" ? props.vcpu : Number(match?.[2] ?? 0);
  const ramGb = typeof props.ramGb === "number" ? props.ramGb : Number(match?.[3] ?? 0);
  return { kind, vcpu, ramGb };
}

const hostItem = (zone: BoardSnapshot["zones"][number]) =>
  typeof zone.props.priceItem === "string" ? zone.props.priceItem : "host.vps.2-8";

/**
 * The bill before the first live check, from the board and the price table: one line per
 * host and per part outside a host. The live check adds usage lines (storage, egress).
 */
export function staticInvoice(board: BoardParts, catalog: Catalog, prices: PriceTable): CostLine[] {
  const lines: CostLine[] = [];
  const hosts = new Set<string>();
  for (const zone of board.zones) {
    if (zone.type !== "zone.host") continue;
    hosts.add(zone.id);
    const item = hostItem(zone);
    const price = prices.items[item];
    if (!price) continue;
    const base = hostSize(item);
    const size = hostSize(item, zone.props);
    const scale = Math.max(
      1,
      base.vcpu > 0 ? size.vcpu / base.vcpu : 1,
      base.ramGb > 0 ? size.ramGb / base.ramGb : 1,
    );
    lines.push({
      item,
      partId: zone.id,
      quantity: scale,
      unit: "month",
      unitCostUsd: price.usd,
      costUsdMonth: price.usd * scale,
    });
  }
  const inHost = (parent: string | null) => {
    for (let id = parent, depth = 0; id && depth < 16; depth++) {
      if (hosts.has(id)) return true;
      id = board.zones.find((zone) => zone.id === id)?.parent ?? null;
    }
    return false;
  };
  for (const part of board.parts) {
    const spec = specOf(catalog, part.type);
    if (!spec) continue;
    const props = part.props as Record<string, unknown>;
    if (spec.behaviour !== "path" && inHost(part.parent) && !flagProp(props, "managed", spec))
      continue;
    const price = prices.items[spec.priceItem];
    if (price?.unit !== "month") continue;
    const scale =
      spec.behaviour === "path" || spec.family === "clients"
        ? 1
        : Math.max(1, numberProp(props, "replicas", spec, 1)) *
          Math.max(
            numberProp(props, "vcpu", spec, spec.capacity.vcpu) /
              Math.max(0.001, spec.capacity.vcpu),
            numberProp(props, "ramGb", spec, spec.capacity.ramGb) /
              Math.max(0.001, spec.capacity.ramGb),
          );
    lines.push({
      item: spec.priceItem,
      partId: part.id,
      quantity: scale,
      unit: "month",
      unitCostUsd: price.usd,
      costUsdMonth: price.usd * scale,
    });
  }
  return lines;
}

export type BillSource =
  | { kind: "host"; item: string; host: HostSize }
  | { kind: "part"; type: string; partId: string | null }
  | { kind: "usage"; usage: UsageKind; type: string | null; partId: string | null };
export type UsageKind =
  | "egress"
  | "storage"
  | "requests"
  | "tokens"
  | "memory"
  | "ingest"
  | "other";

export interface BillRow {
  key: string;
  source: BillSource;
  /** Lines with the same name and price share one row. */
  count: number;
  usd: number;
}

const priced = (catalog: Catalog, item: string): PartSpec | undefined =>
  (Array.isArray(catalog)
    ? (catalog as readonly PartSpec[])
    : [...(catalog as ReadonlyMap<string, PartSpec>).values()]
  ).find((spec) => spec.priceItem === item);

const usageOf = (item: string): UsageKind =>
  item.startsWith("egress.") || item === "transfer.overage"
    ? "egress"
    : item.startsWith("storage.")
      ? "storage"
      : item.startsWith("requests.")
        ? "requests"
        : item.startsWith("llm.")
          ? "tokens"
          : item === "memory.cache"
            ? "memory"
            : item === "observability.ingest"
              ? "ingest"
              : "other";

/** The invoice as bill rows: hosts first, then parts, then usage. Free lines drop out. */
export function billRows(
  invoice: readonly CostLine[],
  board: BoardParts,
  catalog: Catalog,
): BillRow[] {
  const rows = new Map<string, BillRow>();
  for (const line of invoice) {
    if (!(line.costUsdMonth > 0.0049)) continue;
    let source: BillSource, key: string;
    const zone = board.zones.find((item) => item.id === line.partId);
    const part = board.parts.find((item) => item.id === line.partId);
    if (line.item.startsWith("host.")) {
      const host = hostSize(line.item, zone?.props);
      source = { kind: "host", item: line.item, host };
      key = `host:${host.kind}:${host.vcpu}:${host.ramGb}:${line.costUsdMonth}`;
    } else if (part && specOf(catalog, part.type)?.priceItem === line.item) {
      source = { kind: "part", type: part.type, partId: part.id };
      key = `part:${part.type}:${line.costUsdMonth}`;
    } else if (!part && !zone && priced(catalog, line.item)) {
      // A part that left the board before the next live check: its catalog name.
      const type = priced(catalog, line.item)?.id ?? line.item;
      source = { kind: "part", type, partId: null };
      key = `part:${type}:${line.costUsdMonth}`;
    } else {
      const usage = usageOf(line.item);
      source = { kind: "usage", usage, type: part?.type ?? null, partId: part?.id ?? null };
      key = `usage:${usage}:${line.partId ?? ""}`;
    }
    const known = rows.get(key);
    if (known) {
      known.count += 1;
      known.usd += line.costUsdMonth;
    } else rows.set(key, { key, source, count: 1, usd: line.costUsdMonth });
  }
  const order = { host: 0, part: 1, usage: 2 } as const;
  return [...rows.values()].sort((a, b) => order[a.source.kind] - order[b.source.kind]);
}

export type TrayCost =
  | { kind: "host"; host: string }
  | { kind: "hostOrPrice"; host: string; usd: number }
  | { kind: "price"; usd: number }
  | { kind: "usage" }
  | { kind: "free" };

/**
 * What a new part of this type costs on this level. A part that lands inside a host runs on
 * the host and adds no line to the bill (unless it is a managed service).
 */
export function trayCost(
  type: string,
  level: Pick<LevelSpec, "given">,
  catalog: Catalog,
  prices: PriceTable,
  /** The trace the guide points at, for a guided level. */
  trace?: string,
): TrayCost {
  const spec = specOf(catalog, type);
  const price = spec ? prices.items[spec.priceItem] : undefined;
  const scale = spec
    ? Math.max(1, numberProp({}, "replicas", spec, 1)) *
      Math.max(
        numberProp({}, "vcpu", spec, spec.capacity.vcpu) / Math.max(0.001, spec.capacity.vcpu),
        numberProp({}, "ramGb", spec, spec.capacity.ramGb) / Math.max(0.001, spec.capacity.ramGb),
      )
    : 1;
  const usd = price && price.unit === "month" ? price.usd * scale : null;
  const own: TrayCost = price
    ? usd === null
      ? { kind: "usage" }
      : usd > 0
        ? { kind: "price", usd }
        : { kind: "free" }
    : { kind: "free" };
  const given = level.given;
  const hosts = given.zones.filter((zone) => zone.type === "zone.host");
  if (!spec || hosts.length === 0 || flagProp({}, "managed", spec)) return own;
  const host = hostSize(hostItem(hosts[0] as BoardSnapshot["zones"][number])).kind;
  const parentOf = (id: string) => given.parts.find((part) => part.id === id)?.parent ?? null;
  const isHost = (id: string | null) => Boolean(id && hosts.some((zone) => zone.id === id));
  const inside = (link: BoardSnapshot["connections"][number]) => {
    const from = parentOf(link.from.node);
    return isHost(from) && from === parentOf(link.to.node);
  };
  const guided = trace ? given.connections.find((link) => link.id === trace) : undefined;
  if (guided) return inside(guided) ? { kind: "host", host } : own;
  const clients = new Set(
    given.parts
      .filter((part) => specOf(catalog, part.type)?.family === "clients")
      .map((part) => part.id),
  );
  const inner = given.connections.filter(
    (link) => !clients.has(link.from.node) && !clients.has(link.to.node),
  );
  if (inner.length > 0 && inner.every(inside)) return { kind: "host", host };
  if (own.kind === "price") return { kind: "hostOrPrice", host, usd: own.usd };
  return own;
}
