import type { Vec2 } from "../iso";

/**
 * Indexing: a table of 1,000,000 rows. Without an index a query reads every row (a full
 * scan). A balanced tree with 100 keys per page finds a row in ceil(log100(rows)) = 3 page
 * reads, plus the row: 4 reads. Each insert also changes the index: 2 disk writes, not 1.
 */
export const INDEX = {
  rows: 1_000_000,
  fanout: 100,
  start: true,
  /** Row cells on the table package (8 x 8), and the row the query looks for. */
  grid: 8,
  target: 41,
} as const;

export function index(on: boolean) {
  const depth = Math.ceil(Math.log(INDEX.rows) / Math.log(INDEX.fanout));
  return {
    on,
    depth,
    /** Reads per query: pages of the tree and the row, or every row. */
    reads: on ? depth + 1 : INDEX.rows,
    /** Disk writes per insert: the row, and the index page. */
    writes: on ? 2 : 1,
  };
}

/** World layout: the API, the index package (a tree of pages), the table package. */
export const INDEX_LAYOUT = {
  board: { w: 222, d: 108 },
  api: { x: 8, y: 30, w: 30, d: 30 },
  index: { x: 62, y: 54, w: 56, d: 44 },
  table: { x: 138, y: 14, w: 72, d: 76 },
  scan: 45,
  /** The API leg on its front side that feeds the index. */
  look: 23,
  /** Where the index lane enters the table. */
  enter: 76,
} as const;

/** Tree pages on the index top: one root, 3 inner pages, 9 leaves. Plan centers. */
export function treePages(): { root: Vec2; inner: Vec2[]; leaves: Vec2[] } {
  const { index: ix } = INDEX_LAYOUT;
  const cy = ix.y + ix.d / 2;
  return {
    root: [ix.x + 10, cy],
    inner: [-12, 0, 12].map((dy) => [ix.x + 25, cy + dy] as Vec2),
    leaves: Array.from({ length: 9 }, (_, k) => [ix.x + 43, ix.y + 6 + k * 4] as Vec2),
  };
}

/** The tree path to a row: its leaf (9 leaves) and the inner page above it. */
export function treePath(row: number): { inner: number; leaf: number } {
  const leaf = row % 9;
  return { inner: Math.floor(leaf / 3), leaf };
}

/** Plan rectangle of row cell i on the table. */
export function rowCell(i: number) {
  const { table } = INDEX_LAYOUT;
  const pitch = (table.w - 12) / INDEX.grid;
  const pitchY = (table.d - 12) / INDEX.grid;
  return {
    x: table.x + 6 + (i % INDEX.grid) * pitch,
    y: table.y + 6 + Math.floor(i / INDEX.grid) * pitchY,
    w: pitch - 1.4,
    d: pitchY - 1.4,
  };
}

/** Lanes: API to table (scan), API to index, index to table. */
export function indexLanes(): Record<"scan" | "look" | "fetch", Vec2[]> {
  const { api, index: ix, table } = INDEX_LAYOUT;
  const L = INDEX_LAYOUT;
  const y = ix.y + ix.d / 2;
  return {
    scan: [
      [api.x + api.w + 3.2, L.scan],
      [table.x - 3.2, L.scan],
    ],
    look: [
      [L.look, api.y + api.d + 3.2],
      [L.look, y - 6],
      [L.look + 6, y],
      [ix.x - 3.2, y],
    ],
    fetch: [
      [ix.x + ix.w + 3.2, L.enter],
      [table.x - 3.2, L.enter],
    ],
  };
}
