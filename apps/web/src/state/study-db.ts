import { type DBSchema, type IDBPDatabase, openDB } from "idb";

/**
 * Study data on this device: the IndexedDB database `cogore-study`. One table of small
 * rows, so that the account sync can move each row on its own (last write wins).
 */
/** The kinds of the account sync (`crates/api/src/handlers/study/item.rs`), and `local`. */
export type RowKind =
  /** Status of a lesson. Key: the lesson id. Another finished step has `<kind>:<id>`. */
  | "lesson"
  /** A review card with its schedule. Key: see study-review.ts. Own cards hold their text. */
  | "card"
  /** The log: one answer, or one rating with a `review:` key. Append only. */
  | "answer"
  | "setting"
  /** Text of the learner. */
  | "note"
  /** One interview round. */
  | "round"
  /** XP and counts of one day on one device. Key: `2026-12-29/<device>`. */
  | "day"
  /** Never leaves this device: a skip test in progress, the sync cursor. */
  | "local";

export interface Row {
  /** The account id, or an empty string for a guest. */
  owner: string;
  kind: RowKind;
  key: string;
  value: unknown;
  updatedAt: string;
  deleted: boolean;
  /** 1 while the account does not have this version. */
  pending: 0 | 1;
}

export interface StudyDb {
  get(owner: string, kind: RowKind, key: string): Promise<Row | undefined>;
  /** Rows of one kind that are not deleted, in key order. */
  list(owner: string, kind: RowKind): Promise<Row[]>;
  /** Every row of an owner, with deleted rows. */
  all(owner: string): Promise<Row[]>;
  pending(owner: string, limit: number): Promise<Row[]>;
  put(rows: readonly Row[]): Promise<void>;
  /** Changes rows in one transaction. `change` gets the stored row and gives the new one, or null. */
  merge(
    rows: readonly Row[],
    change: (stored: Row | undefined, row: Row) => Row | null,
  ): Promise<void>;
  /** Removes rows for good, with no trace for the sync. */
  drop(rows: readonly Row[]): Promise<void>;
  /** Removes every row of an owner. */
  clear(owner: string): Promise<void>;
}

interface Schema extends DBSchema {
  rows: {
    key: [string, string, string];
    value: Row;
    indexes: { pending: [string, number] };
  };
}
const id = (row: Row): [string, string, string] => [row.owner, row.kind, row.key];

function indexedDb(): StudyDb {
  let opened: Promise<IDBPDatabase<Schema>> | undefined;
  const open = () => {
    opened ??= openDB<Schema>("cogore-study", 1, {
      upgrade(db) {
        db.createObjectStore("rows", { keyPath: ["owner", "kind", "key"] }).createIndex("pending", [
          "owner",
          "pending",
        ]);
      },
      blocking() {
        void opened?.then((db) => db.close());
        opened = undefined;
      },
      terminated() {
        opened = undefined;
      },
    }).catch((error) => {
      opened = undefined;
      throw error;
    });
    return opened;
  };
  // An array sorts after every string, so [] ends the range of a prefix.
  const range = (...prefix: string[]) =>
    IDBKeyRange.bound(prefix, [...prefix, []] as unknown as string[]);
  return {
    get: async (owner, kind, key) => (await open()).get("rows", [owner, kind, key]),
    list: async (owner, kind) =>
      (await (await open()).getAll("rows", range(owner, kind))).filter((row) => !row.deleted),
    all: async (owner) => (await open()).getAll("rows", range(owner)),
    pending: async (owner, limit) =>
      (await open()).getAllFromIndex(
        "rows",
        "pending",
        [owner, 1],
        Number.isFinite(limit) ? limit : undefined,
      ),
    async put(rows) {
      const tx = (await open()).transaction("rows", "readwrite");
      for (const row of rows) void tx.store.put(row);
      await tx.done;
    },
    async merge(rows, change) {
      const tx = (await open()).transaction("rows", "readwrite");
      for (const row of rows) {
        const next = change(await tx.store.get(id(row)), row);
        if (next) void tx.store.put(next);
      }
      await tx.done;
    },
    async drop(rows) {
      const tx = (await open()).transaction("rows", "readwrite");
      for (const row of rows) void tx.store.delete(id(row));
      await tx.done;
    },
    async clear(owner) {
      const tx = (await open()).transaction("rows", "readwrite");
      void tx.store.delete(range(owner));
      await tx.done;
    },
  };
}

/** For tests, and for a browser that blocks IndexedDB: the page works until it closes. */
export function memoryDb(): StudyDb {
  const rows = new Map<string, Row>();
  const name = (row: Pick<Row, "owner" | "kind" | "key">) =>
    JSON.stringify([row.owner, row.kind, row.key]);
  const of = (owner: string) =>
    [...rows.values()]
      .filter((row) => row.owner === owner)
      .sort((a, b) => (a.key < b.key ? -1 : a.key > b.key ? 1 : 0));
  return {
    get: async (owner, kind, key) => rows.get(name({ owner, kind, key })),
    list: async (owner, kind) => of(owner).filter((row) => row.kind === kind && !row.deleted),
    all: async (owner) => of(owner),
    pending: async (owner, limit) =>
      of(owner)
        .filter((row) => row.pending)
        .slice(0, limit),
    async put(next) {
      for (const row of next) rows.set(name(row), structuredClone(row));
    },
    async merge(next, change) {
      for (const row of next) {
        const value = change(rows.get(name(row)), row);
        if (value) rows.set(name(value), structuredClone(value));
      }
    },
    async drop(gone) {
      for (const row of gone) rows.delete(name(row));
    },
    async clear(owner) {
      for (const [key, row] of rows) if (row.owner === owner) rows.delete(key);
    },
  };
}

let database: Promise<StudyDb> | undefined;
export function studyDb(): Promise<StudyDb> {
  database ??= (async () => {
    if (typeof indexedDB === "undefined") return memoryDb();
    const db = indexedDb();
    try {
      await db.get("", "setting", "probe");
      return db;
    } catch {
      return memoryDb();
    }
  })();
  return database;
}
/** Tests only. */
export function useDb(db: StudyDb) {
  database = Promise.resolve(db);
}
