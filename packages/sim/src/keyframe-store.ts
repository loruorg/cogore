/** Temporary replay data only. This module never opens a board, account, or history database. */
const databaseName = "cogore-sim-keyframes-v1";
const lockPrefix = "cogore:sim-keyframe:";
const uuid = /^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/;
export type KeyframeErrorCode =
  | "unavailable"
  | "quota"
  | "limit"
  | "busy"
  | "ownership"
  | "closed"
  | "conflict"
  | "invalid";
export class KeyframeStoreError extends Error {
  constructor(
    readonly code: KeyframeErrorCode,
    message: string,
    cause?: unknown,
  ) {
    super(message, { cause });
    this.name = "KeyframeStoreError";
  }
}
export interface KeyframeLimits {
  maxFrameBytes: number;
  maxStoredBytes: number;
  maxFrames: number;
  maxPendingBytes: number;
}
interface RunRecord {
  id: string;
  owner: string;
  storedBytes: number;
  frameCount: number;
}
interface FrameRecord {
  run: string;
  tick: number;
  bytes: ArrayBuffer;
}
interface Lease {
  release: () => void;
  finished: Promise<void>;
}
function failure(cause: unknown): KeyframeStoreError {
  if (cause instanceof KeyframeStoreError) return cause;
  return new KeyframeStoreError(
    cause instanceof DOMException && cause.name === "QuotaExceededError" ? "quota" : "unavailable",
    "Temporary replay storage is unavailable.",
    cause,
  );
}
function required() {
  try {
    if (typeof indexedDB === "undefined" || typeof navigator === "undefined" || !navigator.locks)
      throw new KeyframeStoreError(
        "unavailable",
        "Temporary replay storage needs IndexedDB and Web Locks.",
      );
  } catch (cause) {
    throw failure(cause);
  }
}
function validLimits(limits: KeyframeLimits) {
  if (
    !limits ||
    ![limits.maxFrameBytes, limits.maxStoredBytes, limits.maxFrames, limits.maxPendingBytes].every(
      (value) => Number.isSafeInteger(value) && value > 0,
    ) ||
    limits.maxFrames > 17_281 ||
    limits.maxStoredBytes < limits.maxFrameBytes ||
    limits.maxPendingBytes < limits.maxFrameBytes
  )
    throw new KeyframeStoreError("invalid", "The replay storage limits are invalid.");
}
function openDatabase(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    let settled = false;
    const rejectOpen = (cause: unknown) => {
      settled = true;
      clearTimeout(timer);
      reject(failure(cause));
    };
    const timer = setTimeout(
      () => rejectOpen(new Error("Opening replay storage timed out.")),
      5_000,
    );
    let opening: IDBOpenDBRequest;
    try {
      opening = indexedDB.open(databaseName, 1);
    } catch (cause) {
      rejectOpen(cause);
      return;
    }
    opening.onupgradeneeded = () => {
      const db = opening.result;
      db.createObjectStore("runs", { keyPath: "id" });
      db.createObjectStore("frames", { keyPath: ["run", "tick"] }).createIndex("run", "run");
    };
    opening.onblocked = () => rejectOpen(new Error("Replay storage is blocked."));
    const clearOpen = () => {
      opening.onsuccess = null;
      opening.onerror = null;
      opening.onblocked = null;
      opening.onupgradeneeded = null;
    };
    opening.onerror = () => {
      const error = opening.error;
      clearOpen();
      rejectOpen(error);
    };
    opening.onsuccess = () => {
      clearTimeout(timer);
      const db = opening.result;
      clearOpen();
      if (settled) {
        db.close();
        return;
      }
      settled = true;
      db.onversionchange = () => db.close();
      resolve(db);
    };
  });
}
function request<T>(value: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    const clear = () => {
      value.onsuccess = null;
      value.onerror = null;
    };
    value.onsuccess = () => {
      const result = value.result;
      clear();
      resolve(result);
    };
    value.onerror = () => {
      const error = value.error;
      clear();
      reject(error);
    };
  });
}
function transactionDone(tx: IDBTransaction): Promise<void> {
  const done = new Promise<void>((resolve, reject) => {
    const clear = () => {
      tx.oncomplete = null;
      tx.onabort = null;
      tx.onerror = null;
    };
    tx.oncomplete = () => {
      clear();
      resolve();
    };
    tx.onabort = () => {
      const error = tx.error ?? new Error("Replay storage transaction aborted.");
      clear();
      reject(error);
    };
    tx.onerror = () => {}; // onabort reports the final atomic failure.
  });
  void done.catch(() => {});
  return done;
}
async function transaction<T>(
  db: IDBDatabase,
  mode: IDBTransactionMode,
  action: (tx: IDBTransaction) => Promise<T>,
): Promise<T> {
  let tx: IDBTransaction;
  try {
    tx = db.transaction(["runs", "frames"], mode);
  } catch (cause) {
    throw failure(cause);
  }
  const done = transactionDone(tx);
  try {
    const value = await action(tx);
    await done;
    return value;
  } catch (cause) {
    try {
      tx.abort();
    } catch {
      /* The transaction can already be complete or aborted. */
    }
    await done.catch(() => {});
    throw failure(cause);
  }
}
async function acquire(run: string): Promise<Lease> {
  let release!: () => void;
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  let accept!: () => void, reject!: (cause: unknown) => void;
  const acquired = new Promise<void>((resolve, fail) => {
    accept = resolve;
    reject = fail;
  });
  const finished = navigator.locks.request(
    lockPrefix + run,
    { mode: "exclusive", ifAvailable: true },
    async (lock) => {
      if (!lock) throw new KeyframeStoreError("ownership", "The replay run already has an owner.");
      accept();
      await held;
    },
  );
  void finished.catch((cause) => reject(failure(cause)));
  await acquired;
  return { release, finished };
}
async function removeRun(tx: IDBTransaction, run: string): Promise<void> {
  // Key cursors do not clone stored binary frames during cleanup.
  await new Promise<void>((resolve, reject) => {
    const cursor = tx.objectStore("frames").index("run").openKeyCursor(IDBKeyRange.only(run));
    const clear = () => {
      cursor.onsuccess = null;
      cursor.onerror = null;
    };
    cursor.onerror = () => {
      const error = cursor.error;
      clear();
      reject(error);
    };
    cursor.onsuccess = () => {
      const next = cursor.result;
      if (!next) {
        clear();
        resolve();
        return;
      }
      tx.objectStore("frames").delete(next.primaryKey);
      next.continue();
    };
  });
  await request(tx.objectStore("runs").delete(run));
}

export interface KeyframeRun {
  readonly runId: string;
  readonly storedBytes: number;
  readonly frameCount: number;
  readonly pendingBytes: number;
  put(tick: number, input: Uint8Array): Promise<void>;
  get(tick: number): Promise<Uint8Array<ArrayBuffer> | undefined>;
  close(): Promise<void>;
  delete(): Promise<void>;
}
class OwnedKeyframeRun implements KeyframeRun {
  readonly runId: string;
  readonly #owner: string;
  readonly #db: IDBDatabase;
  readonly #lease: Lease;
  readonly #limits: Readonly<KeyframeLimits>;
  readonly #sizes = new Map<number, number>();
  #storedBytes = 0;
  #pendingBytes = 0;
  #active: Promise<unknown> | undefined;
  #closing = false;
  #deleting = false;
  #closeTask: Promise<void> | undefined;
  constructor(db: IDBDatabase, lease: Lease, record: RunRecord, limits: KeyframeLimits) {
    this.#db = db;
    this.#lease = lease;
    this.runId = record.id;
    this.#owner = record.owner;
    this.#limits = Object.freeze({ ...limits });
  }
  get storedBytes() {
    return this.#storedBytes;
  }
  get frameCount() {
    return this.#sizes.size;
  }
  /** Reserved binary structured-clone bytes for one pending read or write. Decimal bytes. */
  get pendingBytes() {
    return this.#pendingBytes;
  }
  async #owned(tx: IDBTransaction) {
    const record = await request<RunRecord | undefined>(tx.objectStore("runs").get(this.runId));
    if (
      !record ||
      record.owner !== this.#owner ||
      record.storedBytes !== this.#storedBytes ||
      record.frameCount !== this.frameCount
    )
      throw new KeyframeStoreError("ownership", "Replay storage ownership changed.");
    return record;
  }
  #tick(tick: number) {
    if (
      !Number.isSafeInteger(tick) ||
      tick < 0 ||
      tick % 50 !== 0 ||
      tick / 50 >= this.#limits.maxFrames
    )
      throw new KeyframeStoreError(
        "invalid",
        "A replay keyframe needs a permitted 50-tick boundary.",
      );
  }
  async #operate<T>(bytes: number, action: () => Promise<T>): Promise<T> {
    if (this.#closing) throw new KeyframeStoreError("closed", "The replay run is closed.");
    if (this.#active)
      throw new KeyframeStoreError("busy", "A replay storage operation is already pending.");
    if (bytes > this.#limits.maxPendingBytes)
      throw new KeyframeStoreError("limit", "Pending replay bytes exceed the limit.");
    this.#pendingBytes = bytes;
    const active = (async () => {
      try {
        const value = await action();
        if (this.#closing)
          throw new KeyframeStoreError(
            "closed",
            "The replay run was closed during storage access.",
          );
        return value;
      } finally {
        this.#pendingBytes = 0;
        this.#active = undefined;
      }
    })();
    this.#active = active;
    return active;
  }
  /** Borrow input until this promise settles. Do not detach or modify it during the operation. */
  async put(tick: number, input: Uint8Array): Promise<void> {
    this.#tick(tick);
    if (
      !(input instanceof Uint8Array) ||
      !(input.buffer instanceof ArrayBuffer) ||
      input.byteOffset !== 0 ||
      input.byteLength !== input.buffer.byteLength ||
      !input.byteLength
    )
      throw new KeyframeStoreError(
        "invalid",
        "A keyframe needs one complete non-shared ArrayBuffer.",
      );
    const buffer = input.buffer;
    const size = input.byteLength,
      existing = this.#sizes.get(tick);
    if (
      size > this.#limits.maxFrameBytes ||
      (!existing &&
        (size > this.#limits.maxStoredBytes - this.#storedBytes ||
          this.frameCount >= this.#limits.maxFrames))
    )
      throw new KeyframeStoreError("limit", "Stored replay bytes or frames exceed the limit.");
    await this.#operate(existing ?? size, async () => {
      await transaction(this.#db, "readwrite", async (tx) => {
        const record = await this.#owned(tx);
        if (existing !== undefined) {
          const previous = await request<FrameRecord | undefined>(
            tx.objectStore("frames").get([this.runId, tick]),
          );
          if (!previous || previous.bytes.byteLength !== existing)
            throw new KeyframeStoreError("ownership", "The stored replay frame changed.");
          const bytes = new Uint8Array(previous.bytes);
          if (
            input.byteLength !== size ||
            bytes.length !== size ||
            bytes.some((byte, index) => byte !== input[index])
          )
            throw new KeyframeStoreError(
              "conflict",
              "A keyframe tick cannot contain different bytes.",
            );
          return;
        }
        if (input.byteLength !== size)
          throw new KeyframeStoreError("invalid", "The borrowed keyframe buffer was detached.");
        await request(
          tx
            .objectStore("frames")
            .add({ run: this.runId, tick, bytes: buffer } satisfies FrameRecord),
        );
        await request(
          tx.objectStore("runs").put({
            ...record,
            storedBytes: record.storedBytes + size,
            frameCount: record.frameCount + 1,
          }),
        );
      });
      if (existing === undefined) {
        this.#storedBytes += size;
        this.#sizes.set(tick, size);
      }
    });
  }
  async get(tick: number): Promise<Uint8Array<ArrayBuffer> | undefined> {
    this.#tick(tick);
    const size = this.#sizes.get(tick);
    return this.#operate(size ?? 0, () =>
      transaction(this.#db, "readonly", async (tx) => {
        await this.#owned(tx);
        if (size === undefined) return undefined;
        const frame = await request<FrameRecord | undefined>(
          tx.objectStore("frames").get([this.runId, tick]),
        );
        if (!frame || !(frame.bytes instanceof ArrayBuffer) || frame.bytes.byteLength !== size)
          throw new KeyframeStoreError("ownership", "The stored replay frame changed.");
        return new Uint8Array(frame.bytes); // Reuse the one structured clone; do not copy it again.
      }),
    );
  }
  #finish(remove: boolean): Promise<void> {
    if (this.#closeTask) {
      if (remove && !this.#deleting)
        return Promise.reject(
          new KeyframeStoreError("closed", "The replay run is already closed."),
        );
      return this.#closeTask;
    }
    this.#closing = true;
    this.#deleting = remove;
    this.#closeTask = (async () => {
      try {
        await this.#active?.catch(() => {});
        if (remove) {
          await transaction(this.#db, "readwrite", async (tx) => {
            // A pending committed put can finish after close starts. Read the durable owner,
            // without requiring the handle's counters to reflect that cancelled result.
            const record = await request<RunRecord | undefined>(
              tx.objectStore("runs").get(this.runId),
            );
            if (!record || record.owner !== this.#owner)
              throw new KeyframeStoreError("ownership", "Replay storage ownership changed.");
            await removeRun(tx, this.runId);
          });
          this.#storedBytes = 0;
          this.#sizes.clear();
        }
      } finally {
        this.#db.close();
        this.#lease.release();
        await this.#lease.finished;
      }
    })();
    return this.#closeTask;
  }
  /** Settle pending access, then release the run for a later orphan cleanup. */
  close(): Promise<void> {
    return this.#finish(false);
  }
  /** Settle pending access, then remove only this owned run. */
  delete(): Promise<void> {
    return this.#finish(true);
  }
}

export async function openKeyframeRun(limits: KeyframeLimits): Promise<KeyframeRun> {
  required();
  validLimits(limits);
  const record = {
    id: crypto.randomUUID(),
    owner: crypto.randomUUID(),
    storedBytes: 0,
    frameCount: 0,
  };
  let lease: Lease;
  try {
    lease = await acquire(record.id);
  } catch (cause) {
    throw failure(cause);
  }
  let db: IDBDatabase | undefined;
  try {
    db = await openDatabase();
    await transaction(db, "readwrite", async (tx) => {
      await request(tx.objectStore("runs").add(record));
    });
    return new OwnedKeyframeRun(db, lease, record, limits);
  } catch (cause) {
    db?.close();
    lease.release();
    await lease.finished;
    throw failure(cause);
  }
}

/** Scan bounded run metadata; acquire each run's lock before removing orphan frames. */
export async function cleanupOrphans(options: {
  limit: number;
  after?: string;
}): Promise<{ deleted: number; skipped: number; next?: string }> {
  required();
  if (
    !Number.isSafeInteger(options.limit) ||
    options.limit < 1 ||
    options.limit > 100 ||
    (options.after !== undefined && !uuid.test(options.after))
  )
    throw new KeyframeStoreError("invalid", "The orphan cleanup cursor or limit is invalid.");
  const db = await openDatabase();
  try {
    const records = await transaction(db, "readonly", async (tx) =>
      request<RunRecord[]>(
        tx
          .objectStore("runs")
          .getAll(
            options.after ? IDBKeyRange.lowerBound(options.after, true) : undefined,
            options.limit + 1,
          ),
      ),
    );
    let deleted = 0,
      skipped = 0;
    for (const record of records.slice(0, options.limit)) {
      if (!uuid.test(record.id))
        throw new KeyframeStoreError("ownership", "Replay metadata has an invalid run ID.");
      await navigator.locks.request(
        lockPrefix + record.id,
        { mode: "exclusive", ifAvailable: true },
        async (lock) => {
          if (!lock) {
            skipped++;
            return;
          }
          await transaction(db, "readwrite", (tx) => removeRun(tx, record.id));
          deleted++;
        },
      );
    }
    const next = records.length > options.limit ? records[options.limit - 1]?.id : undefined;
    return { deleted, skipped, ...(next === undefined ? {} : { next }) };
  } catch (cause) {
    throw failure(cause);
  } finally {
    db.close();
  }
}
