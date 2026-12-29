import type { Vec2 } from "../iso";

/**
 * Trust boundaries: a page holds hidden orders for the agent. Of 100 attacks, 80 use known
 * wording and the filter blocks 95% of those (4 pass); 20 use new wording and all pass. If the
 * agent reads the page, 24 of 100 reach a tool. A separate reader with no tools reads the
 * page and gives the agent only a summary: 0 reach a tool.
 */
export const READER = {
  attacks: 100,
  known: 80,
  blocked: 0.95,
  /** Start: the reader is on. */
  start: true,
  tools: 3,
} as const;

export function reader(on: boolean) {
  const knownPass = Math.round(READER.known * (1 - READER.blocked));
  const newPass = READER.attacks - READER.known;
  const pastFilter = knownPass + newPass;
  return {
    mode: on ? "reader" : "direct",
    knownPass,
    newPass,
    pastFilter,
    passed: on ? 0 : pastFilter,
  } as const;
}

/** Attack i of the 100: every fifth uses new wording; one known attack in twenty passes. */
export function attackPasses(i: number): boolean {
  const k = i % READER.attacks;
  if (k % 5 === 2) return true;
  const known = k - Math.floor((k + 2) / 5);
  return known % 20 === 7;
}

/** World layout: page plate, filter, the reader's socket, agent, three tools. */
export const READER_LAYOUT = {
  board: { w: 224, d: 110 },
  page: { x: 8, y: 14, w: 38, d: 80, h: 2.5 },
  filter: { x: 64, y: 44, w: 20, d: 20 },
  reader: { x: 100, y: 42, w: 22, d: 24 },
  agent: { x: 140, y: 38, w: 30, d: 32 },
  tools: [
    { x: 190, y: 12 },
    { x: 190, y: 46 },
    { x: 190, y: 80 },
  ] as const,
  tool: { w: 22, d: 16 },
  lane: 54,
  /** Where the back and front tool routes leave the agent. */
  tap: 160,
} as const;

/** Text lines on the page: [length, hidden order]. */
export const PAGE_LINES: readonly (readonly [number, boolean])[] = [
  [28, false],
  [22, false],
  [26, false],
  [18, true],
  [27, false],
  [20, false],
  [25, false],
  [24, true],
  [14, false],
  [28, false],
  [21, true],
  [16, false],
];

/** Route from the agent to tool t: out of its back, right or front side, at 0 and 45 degrees. */
export function toolRoute(t: number): Vec2[] {
  const { agent, tools, tool, lane, tap } = READER_LAYOUT;
  const at = tools[t] ?? tools[0];
  const y = at.y + tool.d / 2;
  const x1 = at.x - 3.2;
  if (t === 1)
    return [
      [agent.x + agent.w + 3.2, lane],
      [x1, y],
    ];
  const back = t === 0;
  const edge = back ? agent.y - 3.2 : agent.y + agent.d + 3.2;
  const turn = back ? y + 6 : y - 6;
  return [
    [tap, edge],
    [tap, turn],
    [tap + 6, y],
    [x1, y],
  ];
}

/** The page lane: page edge, filter, through the reader's socket, to the agent. */
export function pageRoutes() {
  const { page, filter, reader: r, agent, lane } = READER_LAYOUT;
  const row = (x0: number, x1: number): Vec2[] => [
    [x0, lane],
    [x1, lane],
  ];
  return {
    toFilter: row(page.x + page.w + 0.4, filter.x - 3.2),
    toReader: row(filter.x + filter.w + 3.2, r.x - 3.2),
    toAgent: row(filter.x + filter.w + 3.2, agent.x - 3.2),
    fromReader: row(r.x + r.w + 3.2, agent.x - 3.2),
  };
}
