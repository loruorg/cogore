import type { Vec2 } from "../iso";

/**
 * Data models: with tables, a product read joins three places (products, attributes, prices):
 * 0.5 ms median, 15,000 queries/s. A brand that 4 products share lives in one place, so a
 * change writes 1. With one document per product, a read touches 1 place: 0.3 ms, 30,000
 * ops/s. Each document keeps its own copy of the brand, so the change writes 4 places.
 */
export const DOCS = {
  /** Start: tables. */
  start: false,
  shared: 4,
  /** Disk pages on the storage top: 6 columns, 4 rows. */
  cols: 6,
  rows: 4,
} as const;

export function docs(documents: boolean) {
  return documents
    ? ({ model: "documents", reads: 1, readMs: 0.3, opsPerSecond: 30_000, writes: 4 } as const)
    : ({ model: "tables", reads: 3, readMs: 0.5, opsPerSecond: 15_000, writes: 1 } as const);
}

export const PAGES = DOCS.cols * DOCS.rows;

/** The table a page holds in tables mode: two columns each of products, attributes, prices. */
export function region(page: number): "p" | "a" | "c" {
  const col = page % DOCS.cols;
  return col < 2 ? "p" : col < 4 ? "a" : "c";
}

/** Page index of table t (0 products, 1 attributes, 2 prices), row r of its 8 pages. */
export function tablePage(t: number, r: number): number {
  const row = Math.floor(r / 2) % DOCS.rows;
  return row * DOCS.cols + t * 2 + (r % 2);
}

/** The pages a read of product n touches: one per table, or its one document. */
export function readPages(documents: boolean, n: number): number[] {
  if (documents) return [n % PAGES];
  const r = n % 8;
  return [tablePage(0, r), tablePage(1, r), tablePage(2, r)];
}

/** The pages the change of the shared brand writes: its one attribute page, or 4 documents. */
export function brandPages(documents: boolean): number[] {
  return documents ? [2, 9, 15, 20] : [tablePage(1, 5)];
}

/** World layout: the API chip and the storage package. */
export const DOCS_LAYOUT = {
  board: { w: 220, d: 104 },
  api: { x: 18, y: 30, w: 36, d: 40 },
  store: { x: 96, y: 12, w: 100, d: 80 },
  read: 42,
  back: 50,
  write: 60,
} as const;

/** Plan rectangle of page k on the storage top. */
export function pageCell(k: number) {
  const { store } = DOCS_LAYOUT;
  const pw = (store.w - 12) / DOCS.cols;
  const pd = (store.d - 12) / DOCS.rows;
  return {
    x: store.x + 6 + (k % DOCS.cols) * pw,
    y: store.y + 6 + Math.floor(k / DOCS.cols) * pd,
    w: pw - 2,
    d: pd - 2,
  };
}

/** The silk frame of table t in tables mode, around its two columns of pages. */
export function tableFrame(t: number) {
  const a = pageCell(t * 2);
  const b = pageCell(PAGES - DOCS.cols + t * 2 + 1);
  return { x: a.x - 1.2, y: a.y - 1.2, w: b.x + b.w - a.x + 2.4, d: b.y + b.d - a.y + 2.4 };
}

/** The lanes between the API and the storage. */
export function docsLanes(): Record<"read" | "back" | "write", Vec2[]> {
  const { api, store } = DOCS_LAYOUT;
  const lane = (y: number): Vec2[] => [
    [api.x + api.w + 3.2, y],
    [store.x - 3.2, y],
  ];
  return {
    read: lane(DOCS_LAYOUT.read),
    back: lane(DOCS_LAYOUT.back),
    write: lane(DOCS_LAYOUT.write),
  };
}
