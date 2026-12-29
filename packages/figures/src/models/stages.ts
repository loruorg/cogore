import type { Vec2 } from "../iso";

/**
 * The challenge stage strip: the given parts of a staged challenge, placed where the board
 * puts them, growing stage by stage. Only the given boards are drawn, never a solution.
 */

/** The fields of a given board that the strip reads (a structural subset of a board). */
export interface GivenBoard {
  parts: readonly { id: string; type: string; x: number; y: number }[];
  connections: readonly { from: { node: string }; to: { node: string } }[];
}

export interface StageInput {
  given: GivenBoard;
  traffic: { classes: readonly { from?: string; rate: { base: number } }[] };
  events: readonly { kind: string; part?: string | null }[];
}

/** One part of the strip: the stage where it first shows, and the stages where it fails. */
export interface StagePart {
  id: string;
  shape: PartShape;
  /** Plan center. */
  x: number;
  y: number;
  stage: number;
  fails: number[];
  /** A traffic source: requests leave it. */
  source: boolean;
}

export interface StageLink {
  from: string;
  to: string;
  stage: number;
}

export interface StagesData {
  parts: StagePart[];
  links: StageLink[];
  /** Per stage: arrivals per second, given parts, given links. */
  stages: { rate: number; parts: number; links: number }[];
  /** Plan size of the board. */
  w: number;
  d: number;
}

export type PartShape = "client" | "store" | "queue" | "cache" | "outside" | "compute";

/** The package a part type gets: its family decides the shape. */
export function shapeOf(type: string): PartShape {
  const family = type.split(".")[0] ?? "";
  if (family === "client") return "client";
  if (family === "cache") return "cache";
  if (["queue", "log", "pubsub"].includes(family)) return "queue";
  if (["db", "store", "chain"].includes(family)) return "store";
  if (["ext", "pay", "geo"].includes(family) || type === "llm.api") return "outside";
  return "compute";
}

/** Board units: a part is 144 x 88 with its corner at (x, y). */
const NODE = { w: 144, h: 88 } as const;
/** Plan units per board unit (a part keeps its size on the board), and the board margin. */
const FIT = { scale: 0.125, margin: 20 } as const;

/** Package size in plan units, by shape. */
export const PACKAGE: Record<PartShape, { w: number; d: number }> = {
  client: { w: 18, d: 11 },
  store: { w: 22, d: 17 },
  queue: { w: 22, d: 13 },
  cache: { w: 18, d: 15 },
  outside: { w: 18, d: 14 },
  compute: { w: 18, d: 15 },
};

/**
 * The strip data of a staged run: each part where it first shows, the links of the given
 * boards, and the arrivals of each stage. Parts keep their board places, scaled to the plan.
 */
export function stagesData(stages: readonly StageInput[]): StagesData {
  const first = new Map<string, { type: string; x: number; y: number; stage: number }>();
  const links = new Map<string, StageLink>();
  stages.forEach((stage, index) => {
    for (const part of stage.given.parts)
      if (!first.has(part.id))
        first.set(part.id, { type: part.type, x: part.x, y: part.y, stage: index });
    for (const link of stage.given.connections) {
      const key = `${link.from.node}>${link.to.node}`;
      if (!links.has(key) && link.from.node !== link.to.node)
        links.set(key, { from: link.from.node, to: link.to.node, stage: index });
    }
  });
  const centers = [...first.values()].map((part) => [part.x + NODE.w / 2, part.y + NODE.h / 2]);
  const xs = centers.map(([x]) => x as number);
  const ys = centers.map(([, y]) => y as number);
  const minX = Math.min(...xs);
  const minY = Math.min(...ys);
  const spanX = Math.max(1, Math.max(...xs) - minX);
  const spanY = Math.max(1, Math.max(...ys) - minY);
  const scale = FIT.scale;
  const sources = new Set(
    stages.flatMap((stage) => stage.traffic.classes.map((entry) => entry.from ?? "")),
  );
  const parts: StagePart[] = [...first].map(([id, part]) => ({
    id,
    shape: shapeOf(part.type),
    x: round(FIT.margin + (part.x + NODE.w / 2 - minX) * scale),
    y: round(FIT.margin + (part.y + NODE.h / 2 - minY) * scale),
    stage: part.stage,
    fails: stages.flatMap((stage, index) =>
      stage.events.some((event) => event.kind === "fail" && event.part === id) ? [index] : [],
    ),
    source: sources.has(id) || shapeOf(part.type) === "client",
  }));
  const known = new Set(parts.map((part) => part.id));
  return {
    parts,
    links: [...links.values()].filter((link) => known.has(link.from) && known.has(link.to)),
    stages: stages.map((stage) => ({
      rate: stage.traffic.classes.reduce((sum, entry) => sum + entry.rate.base, 0),
      parts: stage.given.parts.length,
      links: stage.given.connections.length,
    })),
    w: round(2 * FIT.margin + spanX * scale),
    d: round(2 * FIT.margin + spanY * scale),
  };
}

const round = (value: number) => Math.round(value * 4) / 4;

/**
 * An octilinear route between two plan points: straight legs along the longer axis and one
 * 45 degree leg in the middle.
 */
export function stageRoute(a: Vec2, b: Vec2): Vec2[] {
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  const sx = Math.sign(dx) || 1;
  const sy = Math.sign(dy) || 1;
  const ax = Math.abs(dx);
  const ay = Math.abs(dy);
  if (ax < 0.01 || ay < 0.01) return [a, b];
  if (ax >= ay) {
    const run = (ax - ay) / 2;
    return [a, [a[0] + sx * run, a[1]], [b[0] - sx * run, b[1]], b];
  }
  const run = (ay - ax) / 2;
  return [a, [a[0], a[1] + sy * run], [b[0], b[1] - sy * run], b];
}

/** The stub a source part sends its requests on: out of its +x side. */
export function sourceStub(part: Pick<StagePart, "x" | "y" | "shape">): Vec2[] {
  const half = PACKAGE[part.shape].w / 2;
  return [
    [part.x + half + 3.2, part.y],
    [part.x + half + 14, part.y],
  ];
}

/** The given parts and links at a stage (0-based), as counts. */
export function stageCounts(data: StagesData, stage: number) {
  return {
    parts: data.parts.filter((part) => part.stage <= stage).length,
    links: data.links.filter((link) => link.stage <= stage).length,
  };
}

/** The load words of a stage: its arrivals, or the lab word when it has no request traffic. */
export function stageLoad(
  rate: number,
  locale: string,
  words: Record<string, string>,
  format: (n: number, l: string) => string,
): string {
  return rate > 0
    ? (words.load ?? "{rate}").replace("{rate}", format(rate, locale))
    : (words.lab ?? "");
}

/** Packs the per-stage readout numbers for the live code: "rate,parts|rate,parts". */
export function packStages(data: StagesData): string {
  return data.stages.map((stage) => `${stage.rate},${stage.parts}`).join("|");
}

export function unpackStages(text: string): { rate: number; parts: number }[] {
  return text
    .split("|")
    .filter(Boolean)
    .map((row) => {
      const [rate, parts] = row.split(",").map(Number);
      return { rate: rate ?? 0, parts: parts ?? 0 };
    });
}

/** A small example for the harness and the tests: three stages that grow. */
export const STAGES_EXAMPLE: StageInput[] = [
  {
    given: {
      parts: [
        { id: "web", type: "client.web", x: 16, y: 120 },
        { id: "api", type: "svc.api.fast", x: 360, y: 120 },
      ],
      connections: [{ from: { node: "web" }, to: { node: "api" } }],
    },
    traffic: { classes: [{ from: "web", rate: { base: 1000 } }] },
    events: [],
  },
  {
    given: {
      parts: [
        { id: "web", type: "client.web", x: 16, y: 120 },
        { id: "api", type: "svc.api.fast", x: 360, y: 120 },
        { id: "db", type: "db.postgres", x: 720, y: 120 },
        { id: "cache", type: "cache.redis", x: 560, y: 360 },
      ],
      connections: [
        { from: { node: "web" }, to: { node: "api" } },
        { from: { node: "api" }, to: { node: "db" } },
      ],
    },
    traffic: { classes: [{ from: "web", rate: { base: 4000 } }] },
    events: [],
  },
  {
    given: {
      parts: [
        { id: "web", type: "client.web", x: 16, y: 120 },
        { id: "api", type: "svc.api.fast", x: 360, y: 120 },
        { id: "db", type: "db.postgres", x: 720, y: 120 },
        { id: "cache", type: "cache.redis", x: 560, y: 360 },
        { id: "mobile", type: "client.mobile", x: 16, y: 420 },
        { id: "jobs", type: "queue.worker", x: 360, y: 560 },
      ],
      connections: [
        { from: { node: "web" }, to: { node: "api" } },
        { from: { node: "api" }, to: { node: "db" } },
        { from: { node: "mobile" }, to: { node: "api" } },
      ],
    },
    traffic: {
      classes: [
        { from: "web", rate: { base: 6000 } },
        { from: "mobile", rate: { base: 3000 } },
      ],
    },
    events: [{ kind: "fail", part: "db" }],
  },
];
