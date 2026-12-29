import { LAB_ONLY_PARTS, type PartGauge } from "@cogore/schema";
import type { Point } from "../doc/schema";
import type { PlacementTarget } from "../input/placement";
import type { BoardModel } from "../model/board";
import type { Rect } from "../model/scene";
import { linkPorts } from "../route/ports";
import { previewRoute } from "../route/router";
import { type DragPreview, displayPorts, displayRoute, previewNodes } from "./display-geometry";
import type { BoardMotion, SceneMotion } from "./motion";
import { crackPoints, QUEUE_SEGMENTS, ROLE, type Role } from "./node-state";
import type { SceneCache } from "./scene-cache";
import { boardTones } from "./tones";

export type BoardColors = Record<
  | "mask"
  | "maskRaised"
  | "silk"
  | "silkMuted"
  | "copper"
  | "copperHot"
  | "pad"
  | "chip"
  | "chipInk"
  | "signal"
  | "ok"
  | "warn"
  | "hot"
  | "fail",
  string
>;
interface Painted {
  /** State slot of the part or link this primitive belongs to. */
  slot?: number;
  /** How state values change this primitive. */
  role?: Role;
  /** Segment number for crack and queue roles. */
  index?: number;
}
export type Primitive =
  | (Painted & {
      kind: "path";
      points: Point[];
      color: string;
      width: number;
      fill?: string;
      closed?: boolean;
      dash?: number[];
      nodeId?: string;
      /** Space for a short drag route without moving later GPU geometry. */
      reserve?: number;
      motion?: SceneMotion;
      /** Soft edge in CSS px: drag shadows and heat halos. */
      blur?: number;
      /**
       * Corner radius in world units. The points are then the four corners of a box
       * (top left, top right, bottom right, bottom left) and every renderer draws it round.
       */
      radius?: number;
    })
  | (Painted & {
      kind: "text";
      point: Point;
      text: string;
      color: string;
      size: number;
      weight?: number;
      align?: "left" | "center";
      motion?: SceneMotion;
    });
/** Prices by price item. Only monthly items show on the board. */
export type BoardPrices = Readonly<Record<string, { readonly unit: string; readonly usd: number }>>;
/** Measured text for a part while traffic runs. */
export interface LivePart {
  /** The second line: rate, or used against capacity. */
  detail?: string;
  /** A shorter second line for a small package. */
  short?: string;
  /** Load as a share of capacity. 1 is full. It may pass 1. */
  load?: number;
}
/** Measured board text. The view rebuilds it at most twice a second. */
export interface LiveLabels {
  parts: ReadonlyMap<string, LivePart>;
  /** Live rate text per link id, without the protocol. */
  links: ReadonlyMap<string, string>;
}
/** Unit patterns on the board. `{n}` and the other names take formatted numbers. */
export const boardUnitDefaults = {
  /** A client send rate or a part input rate. */
  rate: "{n} req/s",
  /** Reads that reach a database against its read capacity. */
  reads: "{used} / {capacity} reads/s",
  /** Writes that reach a database against its write capacity. */
  writes: "{used} / {capacity} writes/s",
  /** Requests that reach a service, balancer or cache against its capacity. */
  requests: "{used} / {capacity} req/s",
  /** The size of a part or a host. */
  size: "{cpu} vCPU · {ram} GB",
  /** A cache: input rate and the share of reads it answers. */
  hits: "{n} req/s · {hits}% hits",
  /** The live rate on a link, after the protocol. */
  linkRate: "{n}/s",
  /** A monthly price. */
  price: "{n} USD/mo",
};
export type BoardUnits = typeof boardUnitDefaults;

export interface DisplayOptions {
  colors: BoardColors;
  labelSize?: number;
  partTitle?: (type: string, id: string) => string;
  partDetail?: (type: string, id: string) => string;
  /** Monthly prices for the host label. Without them a host shows its size only. */
  prices?: BoardPrices;
  /** Replaces the computed zone header line. */
  zoneDetail?: (type: string, id: string) => string;
  /** Unit patterns for another language. */
  units?: Partial<BoardUnits>;
  /** Number format for board text. The default groups thousands with commas. */
  formatNumber?: (value: number) => string;
  /** Measured rates and loads. Without them parts show their size. */
  live?: LiveLabels;
  /** Camera zoom for label size and fit. The view passes a quantized step. */
  zoom?: number;
  /** Kept for static exports. Live renderers read gauges from the motion state. */
  metrics?: ReadonlyMap<string, PartGauge>;
  preview?: DragPreview;
  placement?: PlacementTarget;
  grid?: boolean;
  motion?: BoardMotion;
  /** Draw interaction marks above the parts and below the placement ghost. */
  decorate?: (out: Primitive[], zoom: number) => void;
}

/** Board text is never smaller than this on screen. */
export const MIN_TEXT_PX = 11;
/** Quarter-octave zoom steps. Text size and fit change only at a step. */
export function zoomStep(zoom: number) {
  // The small bias keeps a step value on its own step after rounding.
  return 2 ** (Math.floor(Math.log2(Math.max(0.01, zoom)) * 4 + 1e-9) / 4);
}

const widths = new Map<string, number>();
let measure: { font: string; measureText(text: string): { width: number } } | null | undefined;
/** Text advance in world units. Uses the system font when a canvas exists, else an estimate. */
export function textWidth(text: string, size: number, weight = 400): number {
  const key = `${weight}:${text}`;
  let width = widths.get(key);
  if (width === undefined) {
    if (measure === undefined) {
      try {
        const context =
          typeof OffscreenCanvas !== "undefined"
            ? new OffscreenCanvas(1, 1).getContext("2d")
            : typeof document !== "undefined" && typeof document.createElement === "function"
              ? document.createElement("canvas").getContext("2d")
              : null;
        measure = context && typeof context.measureText === "function" ? context : null;
      } catch {
        measure = null;
      }
    }
    if (measure) {
      measure.font = `${weight} 100px system-ui, sans-serif`;
      width = measure.measureText(text).width / 100;
    } else width = text.length * 0.56;
    if (widths.size > 4096) widths.clear();
    widths.set(key, width);
  }
  return width * size;
}

/** Corner radius of a part package in world units. */
export const PART_RADIUS = 10;
/** Corner radius of a zone in world units. */
export const ZONE_RADIUS = 16;
/** The four corners of a box. With `radius` on the primitive it draws as a rounded box. */
export function boxCorners(x: number, y: number, w: number, h: number): Point[] {
  return [
    { x, y },
    { x: x + w, y },
    { x: x + w, y: y + h },
    { x, y: y + h },
  ];
}

const partNames: Record<string, string> = {
  "agent.approvals": "Approval step",
  "agent.memory": "Agent memory",
  "agent.orchestrator": "Agent planner",
  "agent.sandbox": "Code sandbox",
  "agent.workflow": "Agent workflow",
  "batch.cron": "Cron scheduler",
  "batch.engine": "Batch engine",
  "cache.local": "Local cache",
  "cache.memcached": "Memory cache",
  "cache.redis": "Redis cache",
  "cache.semantic": "Semantic cache",
  "chain.indexer": "Chain indexer",
  "chain.l2": "Layer 2 chain",
  "chain.node.account": "Account chain node",
  "chain.node.utxo": "UTXO chain node",
  "chain.rpc": "Chain RPC",
  "client.browser-rt": "Live browsers",
  "client.iot": "IoT devices",
  "client.mobile": "Mobile users",
  "client.partner": "Partner apps",
  "client.web": "Users",
  "db.document": "Document DB",
  "db.graph": "Graph DB",
  "db.kv": "Key-value store",
  "db.mysql": "MySQL",
  "db.olap": "Analytics DB",
  "db.postgres": "Postgres",
  "db.search": "Search index",
  "db.sqlite": "SQLite",
  "db.timeseries": "Time series DB",
  "db.vector": "Vector DB",
  "db.widecolumn": "Wide-column DB",
  "edge.anycast": "Anycast edge",
  "edge.cdn": "CDN",
  "edge.dns": "DNS",
  "edge.fn": "Edge functions",
  "edge.geodns": "Geo DNS",
  "edge.waf": "Web firewall",
  "etl.cdc": "Change capture",
  "ext.api": "External API",
  "ext.email": "Email service",
  "ext.push": "Push service",
  "ext.sms": "SMS service",
  "fin.ledger": "Ledger",
  "fin.matching": "Matching engine",
  "fin.oracle": "Price oracle",
  "game.server": "Game server",
  "host.ded.2-8": "Dedicated 2 vCPU 8 GB",
  "host.ded.8-32": "Dedicated 8 vCPU 32 GB",
  "host.gpu.h100": "GPU server (H100)",
  "host.gpu.l4": "GPU server (L4)",
  "host.vps.1-2": "VPS 1 vCPU 2 GB",
  "host.vps.2-4": "VPS 2 vCPU 4 GB",
  "host.vps.2-8": "VPS 2 vCPU 8 GB",
  "host.vps.4-16": "VPS 4 vCPU 16 GB",
  "host.vps.4-8": "VPS 4 vCPU 8 GB",
  "host.vps.8-32": "VPS 8 vCPU 32 GB",
  "iot.mqtt": "MQTT broker",
  "llm.api": "LLM API",
  "llm.gateway": "LLM gateway",
  "llm.server": "LLM server",
  "log.kafka": "Kafka log",
  "media.packager": "Media packager",
  "media.transcoder": "Transcoder",
  "ml.embed": "Embedding model",
  "ml.features": "Feature store",
  "ml.model.cpu": "Model (CPU)",
  "ml.model.gpu": "Model (GPU)",
  "ml.registry": "Model registry",
  "ml.trainer": "Model trainer",
  "net.gateway": "API gateway",
  "net.lb.l4": "Load balancer (L4)",
  "net.lb.l7": "Load balancer (L7)",
  "net.nat": "NAT gateway",
  "net.vpn": "VPN",
  "obs.alerts": "Alerts",
  "obs.logs": "Log store",
  "obs.metrics": "Metrics",
  "obs.synthetic": "Synthetic checks",
  "obs.traces": "Trace store",
  "pay.provider": "Payment provider",
  "pay.recon": "Reconciliation",
  "pubsub.managed": "Managed pub/sub",
  "queue.dispatcher": "Job dispatcher",
  "queue.inbox": "Job inbox",
  "queue.managed": "Managed queue",
  "queue.producer": "Job producer",
  "queue.rabbit": "Message broker",
  "queue.records": "Job store",
  "queue.timer": "Delay queue",
  "queue.work": "Work queue",
  "queue.worker": "Queue worker",
  "rtc.sfu": "Media router",
  "rtc.stun": "STUN server",
  "rtc.turn": "TURN relay",
  "sec.bot": "Bot filter",
  "sec.idp": "Identity provider",
  "sec.kms": "Key service",
  "sec.secrets": "Secret store",
  "store.block": "Block storage",
  "store.file": "File storage",
  "store.object": "Object storage",
  "store.object.cold": "Cold storage",
  "stream.proc": "Stream processor",
  "svc.api.fast": "API server",
  "svc.api.node": "Node API",
  "svc.api.python": "Python API",
  "svc.auth": "Auth service",
  "svc.bff": "App backend",
  "svc.pooler": "Connection pooler",
  "svc.ratelimit": "Rate limiter",
  "svc.scheduler": "Scheduler",
  "svc.worker": "Worker",
  "svc.ws-gateway": "WebSocket gateway",
  "wallet.cold": "Cold wallet",
  "wallet.hot": "Hot wallet",
  "wallet.hsm": "HSM wallet",
  "wallet.mpc": "MPC wallet",
  "geo.city": "City",
  "geo.ground": "Ground station",
  "geo.landing": "Cable landing",
  "geo.tower": "Radio tower",
  "geo.sat": "Satellite",
  "geo.sat.forward": "Relay satellite",
  "geo.earth.100g": "Fiber 100G",
  "geo.laser.200g": "Laser link 200G",
  "geo.radio.100g": "Radio link 100G",
  "lb.l7": "Load balancer",
  "queue.rabbitmq": "Message queue",
  "zone.host": "Host",
  "zone.region": "Region",
  "zone.az": "Zone",
  "zone.vpc": "Network",
};

/** Short display name of a catalog part type. Unknown types read as capitalized words. */
/** Path lab part types and the zone that holds a Path data center. */
const pathPartNames: Record<string, string> = {
  "hw.core": "CPU core",
  "hw.dram": "DRAM",
  "hw.gpu.h100": "GPU (H100)",
  "hw.l1": "L1 cache",
  "hw.l2": "L2 cache",
  "hw.l3": "L3 cache",
  "hw.nic": "NIC",
  "hw.numa": "NUMA link",
  "hw.nvme": "NVMe drive",
  "hw.pcie": "PCIe bus",
  "net.ib.ndr": "InfiniBand switch",
  "net.nvswitch": "NVLink switch",
  "net.switch.leaf": "Leaf switch",
  "net.switch.spine": "Spine switch",
  "net.switch.tor": "Top-of-rack switch",
  "zone.datacenter": "Data center",
};

const shortWords: Record<string, string> = {
  cpu: "CPU",
  dram: "DRAM",
  gpu: "GPU",
  hbm: "HBM",
  ib: "IB",
  l1: "L1",
  l2: "L2",
  l3: "L3",
  ndr: "NDR",
  nic: "NIC",
  numa: "NUMA",
  nvme: "NVMe",
  pcie: "PCIe",
  ram: "RAM",
  sxm: "SXM",
  tor: "ToR",
};
/**
 * Plain words for a Path id or setting value: "hw.l1.delay" is "L1", "hw.nic.25g" is
 * "NIC 25G", "glassBackup" is "Glass backup" and "200ns" is "200 ns".
 */
export function pathValueName(id: string): string {
  const words = id
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .split(/[\s._-]+/)
    .map((word) => word.toLowerCase())
    .filter((word) => word && !["hw", "net", "geo", "delay"].includes(word))
    // A level prefix such as "metal06" names the level, not the thing.
    .filter((word) => !/^[a-z]+\d{2}$/.test(word));
  if (words.length === 0) return id;
  return words
    .map((word, index) => {
      const short = shortWords[word];
      if (short) return short;
      const time = /^(\d+)(ns|us|ms)$/.exec(word);
      if (time) return `${time[1]} ${time[2] === "us" ? "\u00b5s" : time[2]}`;
      if (/^\d+[a-z]$/.test(word) || /^[a-z]\d+$/.test(word)) return word.toUpperCase();
      return index === 0 ? word.charAt(0).toUpperCase() + word.slice(1) : word;
    })
    .join(" ");
}

/** Path lab parts: their role or setting is the second line, never a replica count. */
const pathParts: ReadonlySet<string> = new Set(
  LAB_ONLY_PARTS.filter(([, scope]) => scope === "path").map(([id]) => id),
);
/** The role or setting of a Path lab part, or undefined for other parts. */
function pathDetail(node: { type: string; props: Record<string, unknown> }): string | undefined {
  if (!pathParts.has(node.type)) return undefined;
  const value = node.props.role ?? node.props.configuration;
  return typeof value === "string" && value ? pathValueName(value) : "";
}

const grouping = new Intl.NumberFormat("en-US", { maximumFractionDigits: 2 });
/**
 * Rates and sizes in board text: 2,000 and 0.25. Rates round to two significant digits from
 * 100 up, to whole numbers from 10, and to one decimal below 10.
 */
export function boardNumber(value: number, significant = false): string {
  if (!Number.isFinite(value)) return "0";
  if (significant && Math.abs(value) >= 100) {
    const step = 10 ** (Math.floor(Math.log10(Math.abs(value))) - 1);
    return grouping.format(Math.round(value / step) * step);
  }
  if (significant && Math.abs(value) >= 10) return grouping.format(Math.round(value));
  if (significant) return grouping.format(Math.round(value * 10) / 10);
  return grouping.format(Math.round(value * 100) / 100);
}

/** Fill a unit pattern. */
export function unitText(pattern: string, values: Readonly<Record<string, string>>): string {
  return pattern.replace(/\{(\w+)\}/g, (match, key: string) => values[key] ?? match);
}

export function partName(type: string): string {
  return (
    partNames[type] ??
    pathPartNames[type] ??
    type
      .split(/[.-]/)
      .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
      .join(" ")
  );
}

/** Shorten text with an ellipsis until it fits `room`. Empty when not even three letters fit. */
export function fitText(text: string, size: number, room: number, weight = 400) {
  if (textWidth(text, size, weight) <= room) return text;
  const characters = [...text];
  for (let length = characters.length - 1; length >= 3; length--) {
    const next = `${characters.slice(0, length).join("").trimEnd()}\u2026`;
    if (textWidth(next, size, weight) <= room) return next;
  }
  return "";
}

const protocolNames: Record<string, string> = {
  http1: "HTTP/1.1",
  http2: "HTTP/2",
  http3: "HTTP/3",
  grpc: "gRPC",
  graphql: "GraphQL",
  websocket: "WebSocket",
  sse: "SSE",
  longpoll: "Long poll",
  tcp: "TCP",
  udp: "UDP",
  webrtc: "WebRTC",
  amqp: "AMQP",
  kafka: "Kafka",
  mqtt: "MQTT",
  sql: "SQL",
  resp: "Redis",
  s3: "S3",
  dns: "DNS",
  gossip: "Gossip",
  jsonrpc: "JSON-RPC",
};
/** Display name of a protocol id. Unknown ids show in capitals. */
export function protocolName(id: string): string {
  return protocolNames[id] ?? id.toUpperCase();
}

/** One line of text on a package, relative to the package corner. */
export interface PartLine {
  text: string;
  size: number;
  weight: number;
  dx: number;
  dy: number;
}
/** Rows of a package at one zoom. Text is shortened, never scaled below the screen floor. */
export interface PartLayout {
  title?: PartLine;
  detail?: PartLine;
  /** The family glyph: left, top and size. */
  glyph?: { dx: number; dy: number; size: number };
  /** The load bar: center line, left end and the label size. The right end depends on the label. */
  bar?: { dx: number; dy: number; size: number };
}

const PAD = 12;
const GLYPH = 14;

/**
 * Layout of a package: an optional glyph and the title on the first row, the detail line, and
 * a load bar at the bottom. A row that does not fit at this zoom is left out. A detail line that
 * would need an ellipsis is left out too, because a cut number misleads.
 */
export function partLayout(
  title: string,
  detail: string,
  w: number,
  h: number,
  zoom: number,
  labelSize = 14,
  options: { glyph?: boolean; bar?: boolean } = {},
): PartLayout {
  const floor = MIN_TEXT_PX / zoom;
  const titleSize = Math.max(labelSize, floor),
    detailSize = Math.max(11.5, floor),
    barSize = Math.max(10, floor);
  const layout: PartLayout = {};
  if (titleSize * 0.72 > h * 0.5) return layout;
  const glyph = options.glyph === true && titleSize <= 17 && w >= 112;
  const left = glyph ? PAD + GLYPH + 7 : PAD;
  const room = w - left - PAD;
  const text = fitText(title, titleSize, room, 600);
  if (!text) return layout;
  // At phone fit zoom the detail often disappears. Its row can hold the rest of the name.
  if (text !== title && !glyph && titleSize * 2.3 <= h) {
    const split = title.indexOf(" ");
    if (split > 0) {
      const first = title.slice(0, split),
        second = title.slice(split + 1);
      if (
        second &&
        textWidth(first, titleSize, 600) <= room &&
        textWidth(second, titleSize, 600) <= room
      ) {
        const dy = h / 2 - titleSize * 0.24;
        layout.title = { text: first, size: titleSize, weight: 600, dx: left, dy };
        layout.detail = {
          text: second,
          size: titleSize,
          weight: 600,
          dx: left,
          dy: dy + titleSize * 1.12,
        };
        return layout;
      }
    }
  }
  // Without a load bar, the title and detail rows sit in the middle of the package.
  const rows = titleSize * 0.74 + 7 + detailSize * 0.74 + detailSize * 0.26;
  const top = (options.bar ? 14 : Math.max(14, (h - rows) / 2)) + titleSize * 0.74;
  const detailY = top + 7 + detailSize * 0.74;
  const barY = h - 15;
  const shown =
    detail && detailY + detailSize * 0.26 <= h - 8 ? fitText(detail, detailSize, w - PAD * 2) : "";
  const hasDetail = Boolean(shown) && shown === detail;
  const titleY = hasDetail
    ? top
    : Math.min(h - 18, Math.max(top, h / 2 + titleSize * 0.36 - (options.bar ? 8 : 4)));
  layout.title = { text, size: titleSize, weight: 600, dx: left, dy: titleY };
  if (glyph) layout.glyph = { dx: PAD, dy: titleY - titleSize * 0.37 - GLYPH / 2, size: GLYPH };
  if (hasDetail)
    layout.detail = { text: shown, size: detailSize, weight: 500, dx: PAD, dy: detailY };
  const above = hasDetail ? detailY + detailSize * 0.26 : titleY + titleSize * 0.26;
  if (options.bar && above + 6 <= barY - 2 - barSize * 0.37)
    layout.bar = { dx: PAD, dy: barY, size: barSize };
  return layout;
}

/** Title and detail lines for a package. */
export function partLabels(
  title: string,
  detail: string,
  w: number,
  h: number,
  zoom: number,
  labelSize = 14,
): PartLine[] {
  const layout = partLayout(title, detail, w, h, zoom, labelSize);
  return [layout.title, layout.detail].filter((line): line is PartLine => Boolean(line));
}

/** Pill padding around link text, in CSS px. */
const PILL_X = 7,
  PILL_Y = 4.5;
/**
 * Place a trace label on a pill beside its longest straight run, off every part, or not at
 * all. `point` is the text baseline start; `box` is the pill.
 */
export function linkLabel(
  points: readonly Point[],
  text: string,
  zoom: number,
  obstacles: readonly Rect[],
  textSize = 11,
) {
  const size = Math.max(textSize, MIN_TEXT_PX / zoom);
  const width = textWidth(text, size, 600),
    height = size * 0.74,
    padX = PILL_X / zoom,
    padY = PILL_Y / zoom,
    pillW = width + padX * 2,
    pillH = height + padY * 2,
    gap = 9 / zoom;
  let best = -1,
    length = 0;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1],
      b = points[i];
    if (!a || !b) continue;
    const next = Math.hypot(b.x - a.x, b.y - a.y);
    if (next > length) {
      length = next;
      best = i;
    }
  }
  const a = points[best - 1],
    b = points[best];
  if (!a || !b) return undefined;
  const horizontal = Math.abs(b.x - a.x) >= Math.abs(b.y - a.y);
  // The pill must fit inside its own run with a clear margin at both ends.
  if ((horizontal ? pillW : pillH) + 24 / zoom > length) return undefined;
  const margin = 3 / zoom;
  // Try the middle first, then points toward each end, on both sides of the run.
  for (const t of [0.5, 0.38, 0.62, 0.28, 0.72]) {
    const mx = a.x + (b.x - a.x) * t,
      my = a.y + (b.y - a.y) * t;
    const span = (horizontal ? pillW : pillH) / 2 + 10 / zoom;
    if (Math.min(t, 1 - t) * length < span) continue;
    const candidates = horizontal
      ? [
          { x: mx - pillW / 2, y: my - gap - pillH },
          { x: mx - pillW / 2, y: my + gap },
        ]
      : [
          { x: mx + gap, y: my - pillH / 2 },
          { x: mx - gap - pillW, y: my - pillH / 2 },
        ];
    for (const box of candidates) {
      const clear = obstacles.every(
        (o) =>
          box.x + pillW + margin <= o.x ||
          box.x - margin >= o.x + o.w ||
          box.y + pillH + margin <= o.y ||
          box.y - margin >= o.y + o.h,
      );
      if (clear)
        return {
          point: { x: box.x + padX, y: box.y + padY + height },
          size,
          box: { x: box.x, y: box.y, w: pillW, h: pillH },
        };
    }
  }
  return undefined;
}

/** Boxes that board labels must avoid at this zoom: parts, zone edges and zone headers. */
export function labelObstacles(model: BoardModel, zoom: number): readonly Rect[] {
  return partBoxes(model, new Set(), zoomStep(zoom));
}

const boxes = new WeakMap<object, { key: string; list: Rect[] }>();
/**
 * Boxes a trace label must avoid: parts, zone borders and zone headers. The same array returns
 * while nothing moved, so retained link geometry stays valid.
 */
function partBoxes(
  model: BoardModel,
  moving: ReadonlySet<string>,
  zoom: number,
  preview?: DragPreview,
) {
  const shift = moving.size ? `${preview?.dx}:${preview?.dy}` : "";
  const key = `${model.scene.revision.peek()}:${zoom}:${shift}`;
  const found = boxes.get(model.scene);
  if (found?.key === key) return found.list;
  const list: Rect[] = [];
  const edge = 1.5;
  for (const node of model.scene.nodes.values()) {
    const offset = moving.has(node.id) ? preview : undefined;
    const x = node.x + (offset?.dx ?? 0),
      y = node.y + (offset?.dy ?? 0);
    if (node.kind === "part") list.push({ x, y, w: node.w, h: node.h });
    else if (node.kind === "zone") {
      list.push(
        { x: x - edge, y: y - edge, w: node.w + edge * 2, h: edge * 2 },
        { x: x - edge, y: y + node.h - edge, w: node.w + edge * 2, h: edge * 2 },
        { x: x - edge, y: y - edge, w: edge * 2, h: node.h + edge * 2 },
        { x: x + node.w - edge, y: y - edge, w: edge * 2, h: node.h + edge * 2 },
      );
      const size = zoneTextSize(zoom);
      list.push({ x: x + 8, y: y + 6, w: node.w - 16, h: size + 18 });
    }
  }
  boxes.set(model.scene, { key, list });
  return list;
}

/**
 * Path layout: a large Path board (more than 128 links: fabric-08 with 384, the stages of
 * training-cluster with 160) draws no link labels. Each Path link is a cable with the same
 * protocol, and a label on each link hides the board. Smaller boards keep their labels.
 */
function largePathBoard(model: BoardModel): boolean {
  if (model.scene.links.size <= 128) return false;
  for (const node of model.scene.nodes.values()) if (pathParts.has(node.type)) return true;
  return false;
}

/** True for a Path lab part. Its second line is its role or setting. */
export function isPathPart(type: string): boolean {
  return pathParts.has(type);
}

const zoneTextSize = (zoom: number) => Math.max(11.5, MIN_TEXT_PX / zoom);

/** A number prop of a part, or its catalog default. */
export function partNumber(
  model: BoardModel,
  node: { type: string; props: Record<string, unknown> },
  key: string,
): number | undefined {
  const value = node.props[key];
  if (typeof value === "number" && Number.isFinite(value)) return value;
  const spec = model.catalog.get(node.type)?.props[key];
  const fallback = spec && "default" in spec ? spec.default : undefined;
  return typeof fallback === "number" && Number.isFinite(fallback) ? fallback : undefined;
}

/**
 * The header of a zone. A host shows its kind and size on the left and its monthly price on
 * the right, from the zone props and the price table: "VPS · 2 vCPU · 8 GB" and "16 USD/mo".
 */
export function zoneHeader(
  model: BoardModel,
  node: { id: string; type: string; label?: string; props: Record<string, unknown> },
  options: Pick<DisplayOptions, "partTitle" | "prices" | "zoneDetail" | "units" | "formatNumber">,
): { left: string; right: string } {
  const units = options.units ? { ...boardUnitDefaults, ...options.units } : boardUnitDefaults;
  const format = options.formatNumber ?? ((value: number) => boardNumber(value));
  const title = node.label || options.partTitle?.(node.type, node.id) || partName(node.type);
  if (options.zoneDetail)
    return { left: options.zoneDetail(node.type, node.id) || title, right: "" };
  const item = typeof node.props.priceItem === "string" ? node.props.priceItem : "";
  let name = title;
  if (!node.label && item.startsWith("host.")) {
    const kind = (partNames[item] ?? "").replace(/\s+\d.*$/, "");
    if (kind) name = kind;
  }
  const cpu = partNumber(model, node, "vcpu"),
    ram = partNumber(model, node, "ramGb");
  const size =
    node.type === "zone.host" && cpu !== undefined && ram !== undefined
      ? unitText(units.size, { cpu: format(cpu), ram: format(ram) })
      : "";
  const price = item ? options.prices?.[item] : undefined;
  const right =
    price && price.unit === "month" && Number.isFinite(price.usd)
      ? unitText(units.price, { n: format(price.usd) })
      : "";
  return { left: [name, size].filter(Boolean).join(" · "), right };
}

type Glyph = { points: Point[]; closed?: boolean }[];
const arc = (cx: number, cy: number, rx: number, ry: number, from: number, to: number, n = 14) =>
  Array.from({ length: n + 1 }, (_, i) => {
    const t = from + ((to - from) * i) / n;
    return { x: cx + rx * Math.cos(t), y: cy + ry * Math.sin(t) };
  });
const line = (...values: number[]) => {
  const points: Point[] = [];
  for (let i = 0; i + 1 < values.length; i += 2)
    points.push({ x: values[i] ?? 0, y: values[i + 1] ?? 0 });
  return { points };
};
const rect = (x: number, y: number, w: number, h: number) => ({
  points: boxCorners(x, y, w, h),
  closed: true,
});
const glyphs: Record<string, Glyph> = {
  user: [
    { points: arc(7, 4.4, 2.6, 2.6, 0, Math.PI * 2, 16), closed: true },
    { points: arc(7, 13.8, 5.2, 5.2, Math.PI + 0.22, Math.PI * 2 - 0.22, 12) },
  ],
  server: [
    rect(1.5, 2, 11, 10),
    line(1.5, 7, 12.5, 7),
    line(4, 4.5, 4.4, 4.5),
    line(4, 9.5, 4.4, 9.5),
  ],
  db: [
    { points: arc(7, 3.2, 5, 1.8, 0, Math.PI * 2, 18), closed: true },
    line(2, 3.2, 2, 10.8),
    line(12, 3.2, 12, 10.8),
    { points: arc(7, 7, 5, 1.8, 0, Math.PI, 9) },
    { points: arc(7, 10.8, 5, 1.8, 0, Math.PI, 9) },
  ],
  bolt: [line(8.2, 1, 3, 8, 6.8, 8, 5.8, 13, 11, 5.8, 7.2, 5.8, 8.2, 1)],
  queue: [
    line(2.5, 3, 2.5, 11),
    line(5.5, 3, 5.5, 11),
    line(8.5, 3, 8.5, 11),
    line(11, 4.5, 13, 7, 11, 9.5),
  ],
  split: [
    line(1, 7, 5.5, 7),
    line(5.5, 7, 12.5, 2.5),
    line(5.5, 7, 12.5, 7),
    line(5.5, 7, 12.5, 11.5),
  ],
  globe: [
    { points: arc(7, 7, 5.6, 5.6, 0, Math.PI * 2, 20), closed: true },
    { points: arc(7, 7, 2.4, 5.6, 0, Math.PI * 2, 14), closed: true },
    line(1.4, 7, 12.6, 7),
  ],
  box: [rect(1.5, 2, 11, 3), rect(2.5, 5, 9, 7.5), line(5.5, 8, 8.5, 8)],
  external: [
    line(9.5, 8, 9.5, 12.5, 1.5, 12.5, 1.5, 4.5, 6, 4.5),
    line(7, 7, 12.5, 1.5),
    line(8.5, 1.5, 12.5, 1.5, 12.5, 5.5),
  ],
  chip: [
    rect(3, 3, 8, 8),
    line(5.5, 1, 5.5, 3),
    line(8.5, 1, 8.5, 3),
    line(5.5, 11, 5.5, 13),
    line(8.5, 11, 8.5, 13),
    line(1, 5.5, 3, 5.5),
    line(1, 8.5, 3, 8.5),
    line(11, 5.5, 13, 5.5),
    line(11, 8.5, 13, 8.5),
  ],
};
/** The glyph family of a part type. */
export function glyphKind(type: string): keyof typeof glyphs {
  const [head = "", second = ""] = type.split(".");
  if (head === "client") return "user";
  if (head === "db" || head === "fin" || (head === "chain" && second === "node")) return "db";
  if (head === "cache") return "bolt";
  if (["queue", "log", "pubsub", "stream", "etl", "iot"].includes(head)) return "queue";
  if (head === "lb" || (head === "net" && second !== "switch") || type === "svc.ratelimit")
    return "split";
  if (head === "edge" || head === "geo") return "globe";
  if (head === "store" || head === "wallet") return "box";
  if (["ext", "pay", "sec", "llm"].includes(head) && type !== "llm.server") return "external";
  if (head === "hw" || head === "ml" || type === "llm.server" || head === "net") return "chip";
  return "server";
}

/** Fill the rounded box primitive fields. */
function roundBox(
  item: Extract<Primitive, { kind: "path" }>,
  radius: number,
): Extract<Primitive, { kind: "path" }> {
  item.radius = radius;
  item.closed = true;
  return item;
}

export function scenePrimitives(
  model: BoardModel,
  options: DisplayOptions,
  cache?: SceneCache,
): Primitive[] {
  const result: Primitive[] = cache?.output() ?? [],
    colors = options.colors,
    tones = boardTones(colors),
    zoom = options.zoom ?? model.camera.peek().zoom,
    moving = previewNodes(model.scene, options.preview),
    selection = model.selection.peek(),
    motion = options.motion,
    live = options.live,
    units = options.units ? { ...boardUnitDefaults, ...options.units } : boardUnitDefaults,
    format = options.formatNumber ?? ((value: number) => boardNumber(value)),
    hair = 1 / zoom;
  cache?.prepare(
    colors,
    options.labelSize ?? 14,
    model.scene.nodes,
    model.scene.links,
    options.partTitle,
    options.partDetail,
    [options.prices, options.zoneDetail, options.units, options.formatNumber],
  );
  const path = (points: Point[], color: string, width: number, fill?: string) => {
    const item: Extract<Primitive, { kind: "path" }> = {
      kind: "path",
      points,
      color,
      width,
      ...(fill ? { fill, closed: true } : {}),
    };
    result.push(item);
    return item;
  };
  const text = (
    point: Point,
    value: string,
    color: string,
    size: number,
    weight = 400,
  ): Extract<Primitive, { kind: "text" }> => {
    const item = { kind: "text" as const, point, text: value, color, size, weight };
    result.push(item);
    return item;
  };
  for (const node of model.scene.nodes.values()) {
    if (node.kind !== "zone") continue;
    const preview = moving.has(node.id) ? options.preview : undefined;
    const dx = preview?.dx ?? 0,
      dy = preview?.dy ?? 0;
    const stored = cache?.node(node, dx, dy, false, zoom);
    if (stored) {
      result.push(...stored);
      continue;
    }
    const start = result.length;
    const x = node.x + dx,
      y = node.y + dy;
    roundBox(path(boxCorners(x, y, node.w, node.h), tones.zoneEdge, hair, tones.zone), ZONE_RADIUS);
    const size = zoneTextSize(zoom);
    if (size <= node.h / 3) {
      const header = zoneHeader(model, node, options);
      const baseline = y + 12 + size * 0.74 + 3;
      const room = node.w - 32;
      let right = header.right ? textWidth(header.right, size, 600) : 0;
      if (right + 14 / zoom > room) right = 0;
      const pillW = right ? right + 14 / zoom : 0;
      // A narrow zone keeps the price and the kind ("VPS"), and drops the size first. In a
      // zone taller than wide (the phone layout) a link enters at the top center, so the
      // text stays in the left half and the link never crosses it.
      const space = Math.min(
        room - (pillW ? pillW + 12 / zoom : 0),
        node.h > node.w ? node.w / 2 - 16 - 8 / zoom : Number.POSITIVE_INFINITY,
      );
      const left = [header.left, header.left.split(" · ")[0] ?? ""].find(
        (candidate) => candidate && textWidth(candidate, size, 600) <= space,
      );
      if (left) text({ x: x + 16, y: baseline }, left, colors.silkMuted, size, 600);
      if (right) {
        // The price sits on a small pill at the top right, so the bill has a visible source.
        const pillH = size * 0.74 + 9 / zoom,
          px = x + node.w - 16 - pillW,
          py = baseline - size * 0.74 - 4.5 / zoom;
        roundBox(
          path(boxCorners(px, py, pillW, pillH), tones.pillEdge, hair, tones.pill),
          pillH / 2,
        );
        text({ x: px + 7 / zoom, y: baseline }, header.right, colors.silk, size, 600);
      }
    }
    cache?.keepNode(node, dx, dy, false, zoom, result.slice(start));
  }
  const parts = partBoxes(model, moving, zoom, options.preview);
  const quiet = largePathBoard(model);
  for (const [id, link] of model.scene.links) {
    const ports = displayPorts(model.scene, id, options.preview, moving);
    if (!ports) continue;
    const route = displayRoute(model.scene, id, options.preview, moving);
    const selected = selection.has(id),
      labels = zoom >= 0.3 && !quiet;
    const energyStart = motion?.links.get(id) ?? -1;
    const slot = motion?.slot(id) ?? -1;
    const rate = labels && !link.cut ? (live?.links.get(id) ?? "") : "";
    const stored = cache?.link(
      id,
      link,
      route,
      ports.from,
      ports.to,
      selected,
      labels ? zoom : 0,
      energyStart,
      parts,
      slot,
      rate,
    );
    if (stored) {
      result.push(...stored);
      continue;
    }
    const start = result.length;
    const points = route;
    result.push({
      kind: "path",
      points,
      reserve: 4,
      color: link.cut ? colors.fail : selected ? colors.copperHot : colors.copper,
      width: selected ? 2.5 : 1.5,
      ...(link.cut ? { dash: [6, 6] } : {}),
      ...(slot >= 0 ? { slot, role: ROLE.trace } : {}),
      ...(!link.cut && energyStart >= 0
        ? { motion: { kind: "energize" as const, start: energyStart } }
        : {}),
    });
    // A small round port where the trace meets each package.
    for (const [point, delay] of [
      [ports.from, 0],
      [ports.to, 280],
    ] as const) {
      const pad = path(
        [
          { x: point.x - 0.01, y: point.y },
          { x: point.x + 0.01, y: point.y },
        ],
        colors.pad,
        5,
      );
      if (slot >= 0) {
        pad.slot = slot;
        pad.role = ROLE.trace;
      }
      if (!link.cut && energyStart >= 0)
        pad.motion = { kind: "solder", start: energyStart + delay };
    }
    if (labels) {
      const name = link.cut ? "Cut" : protocolName(link.protocol);
      const tail = rate ? ` · ${rate}` : "";
      const place = linkLabel(points, name + tail, zoom, parts, 10.5);
      if (place) {
        roundBox(
          path(
            boxCorners(place.box.x, place.box.y, place.box.w, place.box.h),
            tones.pillEdge,
            hair,
            tones.pill,
          ),
          place.box.h / 2,
        );
        text(place.point, name, link.cut ? colors.fail : colors.silkMuted, place.size, 600);
        if (tail)
          text(
            { x: place.point.x + textWidth(name, place.size, 600), y: place.point.y },
            tail,
            colors.silk,
            place.size,
            600,
          );
      }
    }
    cache?.keepLink(
      id,
      link,
      route,
      ports.from,
      ports.to,
      selected,
      labels ? zoom : 0,
      result.slice(start),
      energyStart,
      parts,
      slot,
      rate,
    );
  }
  for (const node of model.scene.nodes.values()) {
    if (node.kind === "zone") continue;
    const preview = moving.has(node.id) ? options.preview : null;
    const x = node.x + (preview?.dx ?? 0),
      y = node.y + (preview?.dy ?? 0);
    const selected = selection.has(node.id);
    const state = motion?.nodes.get(node.id);
    const slot = motion?.slot(node.id) ?? -1;
    const lab = isPathPart(node.type);
    const client = node.type.startsWith("client.");
    const measured = lab ? undefined : live?.parts.get(node.id);
    let detail = options.partDetail?.(node.type, node.id);
    let strong = false;
    if (detail === undefined) {
      detail = lab ? (pathDetail(node) ?? "") : "";
      if (!lab && measured?.detail) {
        detail = measured.detail;
        strong = true;
      } else if (!lab && client) {
        const send = model.sendRate(node.id);
        if (send !== undefined) {
          detail = unitText(units.rate, { n: format(send) });
          strong = true;
        }
      } else if (!lab) {
        const cpu = partNumber(model, node, "vcpu"),
          ram = partNumber(model, node, "ramGb"),
          copies = partNumber(model, node, "replicas") ?? 1;
        if (cpu !== undefined && ram !== undefined)
          detail =
            unitText(units.size, { cpu: format(cpu), ram: format(ram) }) +
            (copies > 1 ? ` × ${format(copies)}` : "");
      }
    }
    const percent = loadPercentOf(measured?.load);
    // A small package shows the short line when the full line does not fit.
    if (strong && measured?.short && measured.detail === detail) {
      const room = node.w - PAD * 2,
        size = Math.max(11.5, MIN_TEXT_PX / zoom);
      if (textWidth(detail, size, 600) > room) detail = measured.short;
    }
    const key = `${detail}|${strong}|${percent ?? ""}`;
    const stored = cache?.node(
      node,
      preview?.dx ?? 0,
      preview?.dy ?? 0,
      selected,
      zoom,
      state,
      slot,
      key,
    );
    if (stored) {
      result.push(...stored);
      continue;
    }
    const start = result.length;
    const owned = <T extends Primitive>(item: T, role: Role, index?: number): T => {
      if (slot < 0) return item;
      item.slot = slot;
      item.role = role;
      if (index !== undefined) item.index = index;
      return item;
    };
    if (node.kind === "note") {
      const size = Math.max(16, MIN_TEXT_PX / zoom);
      result.push({
        kind: "text",
        point: { x: x + 8, y: y + 8 + size * 0.74 + 4 },
        text: node.label || "Note",
        color: colors.silk,
        size,
      });
    } else {
      const corners = boxCorners(x, y, node.w, node.h);
      if (slot >= 0) {
        // The drag shadow is drawn only while the part is lifted or just released.
        const shadow = roundBox(path(corners, tones.shadow, 0, tones.shadow), PART_RADIUS);
        shadow.blur = 6;
        owned(shadow, ROLE.shadow);
        // Heat: a soft red halo whose strength follows load. The body keeps its color.
        const halo = roundBox(path(corners, colors.hot, 0, colors.hot), PART_RADIUS);
        halo.blur = 14;
        owned(halo, ROLE.glow);
      }
      const body = owned(
        roundBox(path(corners, colors.chip, 0, colors.chip), PART_RADIUS),
        ROLE.body,
      );
      body.nodeId = node.id;
      owned(roundBox(path(corners, tones.edge, hair, undefined), PART_RADIUS), ROLE.edge);
      // Queue depth: eight short steps along the top edge.
      const queueLeft = x + 16,
        queueStep = (node.w - 32) / QUEUE_SEGMENTS;
      for (let i = 0; i < QUEUE_SEGMENTS; i++)
        owned(
          path(
            [
              { x: queueLeft + i * queueStep + 1.5, y: y + 6 },
              { x: queueLeft + (i + 1) * queueStep - 1.5, y: y + 6 },
            ],
            colors.warn,
            2.5,
          ),
          ROLE.queue,
          i,
        );
      const crack = crackPoints(node.id, x, y, node.w, node.h);
      for (let i = 1; i < crack.length; i++) {
        const a = crack[i - 1],
          b = crack[i];
        // Package ink keeps the crack readable on the greyed package in every theme.
        if (a && b) owned(path([a, b], colors.chipInk, 2), ROLE.crack, i - 1);
      }
      if (node.w * zoom >= 40) {
        const title = node.label || options.partTitle?.(node.type, node.id) || partName(node.type);
        const layout = partLayout(title, detail, node.w, node.h, zoom, options.labelSize, {
          glyph: true,
          bar: !client && !lab,
        });
        if (layout.glyph) {
          const { dx, dy, size } = layout.glyph,
            k = size / 14;
          for (const stroke of glyphs[glyphKind(node.type)] ?? []) {
            const item = path(
              stroke.points.map((p) => ({ x: x + dx + p.x * k, y: y + dy + p.y * k })),
              tones.glyph,
              1.3 * k,
            );
            if (stroke.closed) item.closed = true;
            owned(item, ROLE.trim);
          }
        }
        if (layout.title) {
          const line = layout.title;
          owned(
            text({ x: x + line.dx, y: y + line.dy }, line.text, colors.chipInk, line.size, 600),
            ROLE.ink,
          );
        }
        if (layout.detail) {
          const line = layout.detail;
          owned(
            text(
              { x: x + line.dx, y: y + line.dy },
              line.text,
              strong || line.weight === 600 ? colors.chipInk : colors.silkMuted,
              line.size,
              strong ? 600 : line.weight,
            ),
            ROLE.ink,
          );
        }
        if (layout.bar) {
          const bar = layout.bar;
          const right = x + node.w - PAD;
          let end = right;
          if (percent !== undefined) {
            // The share is text, and a warning mark leads it near or over capacity.
            const label = `${percent}%`;
            const width = textWidth(label, bar.size, 600);
            const level = percent >= 100 ? 2 : percent >= 80 ? 1 : 0;
            const mark = level ? bar.size * 0.8 : 0;
            const left = right - width;
            owned(
              text(
                { x: left, y: y + bar.dy + bar.size * 0.37 },
                label,
                colors.chipInk,
                bar.size,
                600,
              ),
              ROLE.ink,
            );
            if (level) {
              const cx = left - 4 - mark / 2,
                cy = y + bar.dy,
                r = mark / 2;
              const triangle = path(
                [
                  { x: cx, y: cy - r },
                  { x: cx + r, y: cy + r * 0.8 },
                  { x: cx - r, y: cy + r * 0.8 },
                ],
                level === 2 ? colors.hot : colors.warn,
                1.2,
                level === 2 ? colors.hot : undefined,
              );
              triangle.closed = true;
              owned(triangle, ROLE.trim);
            }
            end = left - 8 - (level ? mark + 4 : 0);
          }
          if (end - (x + bar.dx) >= 24) {
            const track: Point[] = [
              { x: x + bar.dx + 2, y: y + bar.dy },
              { x: end - 2, y: y + bar.dy },
            ];
            owned(path(track, tones.track, 4), ROLE.track);
            // The meter is a full-width trace. Its measured length comes from the state texture.
            owned(
              path(
                track.map((p) => ({ ...p })),
                tones.meter,
                4,
              ),
              ROLE.meter,
            );
          }
        }
      }
    }
    if (selected) {
      const gap = 5;
      roundBox(
        path(
          boxCorners(x - gap, y - gap, node.w + gap * 2, node.h + gap * 2),
          colors.copperHot,
          Math.max(1.5, 1.5 / zoom),
        ),
        PART_RADIUS + gap,
      );
    }
    cache?.keepNode(
      node,
      preview?.dx ?? 0,
      preview?.dy ?? 0,
      selected,
      zoom,
      result.slice(start),
      state,
      slot,
      key,
    );
  }
  options.decorate?.(result, zoom);
  if (options.placement) {
    const { point, type, linkId } = options.placement;
    if (linkId) {
      // The trace that will take the part: strong ink, with both end ports lit.
      const ports = linkPorts(model.scene, linkId);
      const trace =
        model.scene.routes.get(linkId) ?? (ports ? previewRoute(ports.from, ports.to) : []);
      path(trace, colors.copperHot, 3);
      for (const end of [trace[0], trace.at(-1)])
        if (end)
          path(
            [
              { x: end.x - 0.01, y: end.y },
              { x: end.x + 0.01, y: end.y },
            ],
            colors.copperHot,
            7,
          );
    }
    // The ghost is lifted: 1 px up and left, over a soft shadow.
    const lift = 1 / zoom;
    const shadow = roundBox(
      path(boxCorners(point.x, point.y + 2, 144, 88), tones.shadow, 0, tones.shadow),
      PART_RADIUS,
    );
    shadow.blur = 8;
    shadow.role = ROLE.shadow;
    const corners = boxCorners(point.x - lift, point.y - lift, 144, 88);
    roundBox(path(corners, colors.chip, 0, colors.chip), PART_RADIUS);
    roundBox(path(corners, colors.copperHot, 1.5 * hair), PART_RADIUS);
    const layout = partLayout(partName(type), "", 144, 88, zoom, options.labelSize, {
      glyph: true,
    });
    if (layout.glyph) {
      const { dx, dy, size } = layout.glyph,
        k = size / 14;
      for (const stroke of glyphs[glyphKind(type)] ?? []) {
        const item = path(
          stroke.points.map((p) => ({
            x: point.x - lift + dx + p.x * k,
            y: point.y - lift + dy + p.y * k,
          })),
          tones.glyph,
          1.3 * k,
        );
        if (stroke.closed) item.closed = true;
      }
    }
    for (const line of [layout.title, layout.detail]) {
      if (line)
        text(
          { x: point.x - lift + line.dx, y: point.y - lift + line.dy },
          line.text,
          colors.chipInk,
          line.size,
          line.weight,
        );
    }
  }
  return result;
}

const loadPercentOf = (load: number | undefined) =>
  load === undefined || !Number.isFinite(load) ? undefined : Math.round(Math.max(0, load) * 100);
