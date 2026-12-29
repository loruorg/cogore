import type { CorePack, PriceTable, PriceUnit } from "@cogore/schema";
import pathPhysics from "../../../../../packages/content/catalog/path/physics.json";
import physics from "../../../../../packages/content/catalog/physics.json";

/**
 * Build only. The numbers page reads every value from the content: the physics table
 * (`catalog/physics.json`), the path parts and their physics profiles, the part catalog,
 * the network defaults and the current price table. Nothing on the page is typed by hand.
 */

interface PathPart {
  id: string;
  latency: { median: number };
}
const pathParts = import.meta.glob<PathPart>(
  "../../../../../packages/content/catalog/path/parts/*.json",
  { eager: true, import: "default" },
);

export interface LadderStep {
  /** The message key suffix: `numbers.step.<id>`. */
  id: string;
  /** The time in ms. A range uses its geometric middle. */
  ms: number;
  range?: readonly [number, number];
  /** The length of a light step, in m. */
  lengthM?: number;
}

const fail = (what: string): never => {
  throw new Error(`Numbers page: ${what} is missing from the content.`);
};

/** One-way time of light in a medium over a length, in ms. */
export function lightMs(lengthM: number, groupIndexPpm: number, lightSpeedMps: number): number {
  return ((lengthM * (groupIndexPpm / 1_000_000)) / lightSpeedMps) * 1000;
}

function pathLatency(id: string): number {
  const part = Object.values(pathParts).find((item) => item.id === id);
  return part?.latency.median ?? fail(`path part ${id}`);
}

/** The ladder from the content, fastest first. */
export function ladderSteps(core: Pick<CorePack, "catalog" | "network">): LadderStep[] {
  const fiber =
    physics.media.find((medium) => medium.medium === "smf")?.groupIndexPpm ??
    fail("the fiber medium");
  const light = (id: string, lengthM: number): LadderStep => ({
    id,
    ms: lightMs(lengthM, fiber, physics.lightSpeedMps),
    lengthM,
  });
  const lengths = physics.placementLengthsUm;
  const part = (id: string) => core.catalog.parts[id] ?? fail(`part ${id}`);
  const net = core.network;
  const range = (id: string, value: { min: number; max: number }): LadderStep => ({
    id,
    ms: Math.sqrt(value.min * value.max),
    range: [value.min, value.max],
  });
  const host = part("host.vps.2-8");
  const boot = host.props.bootS;
  const steps: LadderStep[] = [
    { id: "l1", ms: pathLatency("hw.l1") },
    { id: "l2", ms: pathLatency("hw.l2") },
    light("fiberRack", lengths.rack / 1_000_000),
    { id: "l3", ms: pathLatency("hw.l3") },
    { id: "numa", ms: pathLatency("hw.numa") },
    { id: "dram", ms: pathLatency("hw.dram") },
    { id: "tor", ms: pathLatency("net.switch.tor") },
    light("fiberHall", lengths.hall / 1_000_000),
    { id: "nic", ms: pathLatency("hw.nic") },
    light("fiberCampus", lengths.campus / 1_000_000),
    { id: "sameHost", ms: net.sameHostMs },
    { id: "flash", ms: pathLatency("hw.nvme") },
    { id: "cache", ms: part("cache.redis").latency.median },
    { id: "sameZone", ms: net.sameAzMs },
    { id: "crossZone", ms: net.crossAzMs },
    { id: "objectRead", ms: part("store.object").latency.median },
    range("sameContinent", net.sameContinentMs),
    range("mobile", net.clientRttMs.mobile4g ?? fail("the 4G round trip")),
    range("crossContinent", net.crossContinentMs),
    { id: "externalApi", ms: part("ext.api").latency.median },
    { id: "planet", ms: light("planet", 2 * Math.PI * physics.sphereRadiusM).ms },
    { id: "recover", ms: part("cache.redis").failure.recoveryS * 1000 },
    { id: "coldRead", ms: part("store.object.cold").latency.median },
    {
      id: "boot",
      ms: (boot?.type === "number" ? boot.default : fail("the server start time")) * 1000,
    },
  ];
  for (const step of steps)
    if (!Number.isFinite(step.ms) || step.ms <= 0) fail(`a positive time for ${step.id}`);
  return steps.sort((a, b) => a.ms - b.ms);
}

export interface RateRow {
  /** The message key suffix: `numbers.rate.<id>`, or a catalog part. */
  id: string;
  part?: string;
  perVcpu: number;
}

/** Requests one vCPU serves each second, from the catalog defaults the simulator uses. */
export function rateRows(core: Pick<CorePack, "catalog">): RateRow[] {
  const part = (id: string) => core.catalog.parts[id] ?? fail(`part ${id}`);
  const prop = (id: string, key: string) => {
    const value = part(id).props[key];
    return value?.type === "number" ? value.default : fail(`${id} ${key}`);
  };
  const rows: RateRow[] = [
    { id: "lb4", part: "net.lb.l4", perVcpu: 1000 / prop("net.lb.l4", "cpuMs") },
    { id: "cache", part: "cache.redis", perVcpu: part("cache.redis").capacity.opsPerSecond },
    { id: "log", part: "log.kafka", perVcpu: part("log.kafka").capacity.opsPerSecond },
    { id: "kvRead", perVcpu: prop("db.kv", "readsPerVcpu") },
    { id: "lb7", part: "net.lb.l7", perVcpu: 1000 / prop("net.lb.l7", "cpuMs") },
    { id: "queue", part: "queue.rabbit", perVcpu: part("queue.rabbit").capacity.opsPerSecond },
    { id: "sqlRead", perVcpu: prop("db.postgres", "readsPerVcpu") },
    { id: "kvWrite", perVcpu: prop("db.kv", "writesPerVcpu") },
    { id: "apiFast", part: "svc.api.fast", perVcpu: 1000 / prop("svc.api.fast", "cpuMs") },
    { id: "sqlWrite", perVcpu: prop("db.postgres", "writesPerVcpu") },
    { id: "apiNode", part: "svc.api.node", perVcpu: 1000 / prop("svc.api.node", "cpuMs") },
    {
      id: "apiPython",
      part: "svc.api.python",
      perVcpu: 1000 / prop("svc.api.python", "cpuMs"),
    },
  ];
  return rows.sort((a, b) => b.perVcpu - a.perVcpu);
}

export interface LinkRow {
  id: string;
  bitsPerSecond?: number;
  bytesPerSecond?: number;
}

/** Link and bus rates from the network defaults and the path physics profiles. */
export function linkRows(core: Pick<CorePack, "network" | "catalog">): LinkRow[] {
  const profile = (id: string) =>
    (pathPhysics.profiles as Record<string, unknown>[]).find((row) => row.id === id) ??
    fail(`profile ${id}`);
  const number = (id: string, key: string) => {
    const value = profile(id)[key];
    return typeof value === "number" ? value : fail(`${id} ${key}`);
  };
  const kafka = core.catalog.parts["log.kafka"]?.props.brokerMbps;
  return [
    { id: "gpuMemory", bytesPerSecond: number("hw.gpu.h100.sxm", "hbmBytesPerSecond") },
    { id: "gpuPeer", bytesPerSecond: number("hw.gpu.h100.sxm", "peerBytesPerSecond") },
    { id: "nic400", bitsPerSecond: number("hw.nic.400g", "rateBps") },
    { id: "infiniband", bitsPerSecond: number("net.ib.ndr.200ns", "rateBps") },
    { id: "nic100", bitsPerSecond: number("hw.nic.100g", "rateBps") },
    { id: "pcieLane", bitsPerSecond: number("hw.pcie.gen5", "laneRateBps") },
    { id: "nic25", bitsPerSecond: number("hw.nic.25g", "rateBps") },
    { id: "vps", bitsPerSecond: core.network.defaultNicMbps * 1e6 },
    {
      id: "kafka",
      bitsPerSecond: (kafka?.type === "number" ? kafka.default : fail("the broker rate")) * 1e6,
    },
  ];
}

export interface PriceRow {
  /** A catalog part (`host.vps.2-8`) or a usage item (`egress.origin`). */
  id: string;
  part: boolean;
  unit: PriceUnit;
  usd: number;
}
const priceUnits: readonly string[] = [
  "month",
  "gb",
  "gb_month",
  "million_requests",
  "thousand_requests",
  "million_input_tokens",
  "million_output_tokens",
];

/** The price table every level uses most: the current one. */
export function currentPriceTable(core: Pick<CorePack, "levels" | "prices">): PriceTable {
  const uses = new Map<string, number>();
  for (const level of Object.values(core.levels))
    uses.set(level.spec.priceTable, (uses.get(level.spec.priceTable) ?? 0) + 1);
  const id = [...uses].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))[0]?.[0];
  return (id ? core.prices[id] : undefined) ?? fail("a price table");
}

/**
 * Hosts with a monthly price, then usage prices, then one row for the flat price most
 * other parts share.
 */
export function priceRows(table: PriceTable): {
  hosts: PriceRow[];
  usage: PriceRow[];
  flat: number | null;
} {
  const rows = Object.entries(table.items)
    .filter(([, item]) => priceUnits.includes(item.unit))
    .map(([id, item]) => ({ id, unit: item.unit as PriceUnit, usd: item.usd }));
  const hosts = rows
    .filter((row) => row.id.startsWith("host.") && row.unit === "month")
    .map((row) => ({ ...row, part: true }))
    .sort((a, b) => a.usd - b.usd || a.id.localeCompare(b.id));
  const usage = rows
    .filter((row) => row.unit !== "month")
    .map((row) => ({ ...row, part: false }))
    .sort((a, b) => a.id.localeCompare(b.id));
  const counts = new Map<number, number>();
  for (const row of rows)
    if (row.unit === "month" && row.usd > 0 && !row.id.startsWith("host."))
      counts.set(row.usd, (counts.get(row.usd) ?? 0) + 1);
  const flat = [...counts].sort((a, b) => b[1] - a[1])[0];
  return { hosts, usage, flat: flat && flat[1] > 1 ? flat[0] : null };
}
