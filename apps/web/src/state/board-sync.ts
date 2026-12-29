import { createSyncProvider } from "@cogore/api-client/sync";
import { openLocalBoard, roots } from "@cogore/board";
import { ApiError, api, mutation, result } from "../lib/api";
import { localDB, type SavedBoard } from "./local";

const lockName = (storageId: string) => `cogore:board:${storageId}:session`;
const openBoards = new Map<string, number>();

/** Hold this lock until the local document has saved and closed. Tabs may share it. */
export async function holdOpenBoard(storageId: string): Promise<() => void> {
  const opened = () => {
    openBoards.set(storageId, (openBoards.get(storageId) ?? 0) + 1);
    let closed = false;
    return () => {
      if (closed) return;
      closed = true;
      const count = (openBoards.get(storageId) ?? 1) - 1;
      if (count) openBoards.set(storageId, count);
      else openBoards.delete(storageId);
    };
  };
  if (!navigator.locks) return opened();
  return new Promise((resolve, reject) => {
    void navigator.locks
      .request(lockName(storageId), { mode: "shared" }, async () => {
        const remove = opened();
        await new Promise<void>((release) => {
          resolve(() => {
            remove();
            release();
          });
        });
      })
      .catch(reject);
  });
}

/** Read and write in one transaction so a list refresh cannot lose a pending flag. */
export async function updateSavedBoard(id: string, change: Partial<SavedBoard>) {
  const db = await localDB();
  const tx = db.transaction("boards", "readwrite");
  const current = await tx.store.get(id);
  if (current) await tx.store.put({ ...current, ...change });
  await tx.done;
}

type SyncStatus = { working: boolean; failed: boolean };
let status: SyncStatus = { working: false, failed: false };
let running: Promise<void> | undefined;
export function boardSyncStatus() {
  return status;
}
function changed(next: SyncStatus) {
  status = next;
  document.dispatchEvent(new CustomEvent("cogore:boards-sync"));
}

async function syncOne(board: SavedBoard, clearPending: boolean) {
  const local = await openLocalBoard(board.storageId, undefined, {}, false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let rejectConnection: (cause: Error) => void = () => {};
  let connected: () => void = () => {};
  const ready = new Promise<void>((resolve, reject) => {
    connected = resolve;
    rejectConnection = reject;
    timer = setTimeout(() => reject(new Error("Board sync timed out.")), 10_000);
  });
  const provider = createSyncProvider(local.doc, {
    docId: board.id,
    token: async () =>
      result(
        await api.POST("/v1/boards/{id}/token", {
          params: { path: { id: board.id }, header: mutation.params.header },
          signal: AbortSignal.timeout(5_000),
        }),
      ),
    onState: (state) => {
      if (state === "connected") connected();
      else if (state === "closed" || state === "read-only")
        rejectConnection(new Error("Board sync access changed."));
    },
  });
  try {
    void provider.connect().catch(rejectConnection);
    await ready;
    clearTimeout(timer);
    await provider.flush();
    await local.save();
    // A shared editor lock prevents any local edits between the ack and this write.
    // Without Web Locks, retry on later starts rather than risk losing a pending edit.
    await updateSavedBoard(board.id, {
      title: String(roots(local.doc).meta.get("title") ?? board.title),
      pendingSync: !clearPending,
    });
  } finally {
    clearTimeout(timer);
    provider.destroy();
    await local.destroy();
  }
}

async function flush() {
  if (!navigator.onLine) return;
  const db = await localDB();
  const candidates = (await db.getAll("boards")).filter(
    (board) => board.ownerId && board.pendingSync !== false,
  );
  if (!candidates.length) return;
  changed({ working: true, failed: false });
  try {
    // Read the current server identity before opening any private cached document.
    const response = await api.GET("/v1/me", { signal: AbortSignal.timeout(5_000) });
    if (response.response.status === 401) return;
    const owner = result(response).id;
    for (const board of candidates.filter((entry) => entry.ownerId === owner)) {
      if (!navigator.onLine) throw new Error("The connection is offline.");
      if (openBoards.has(board.storageId)) continue;
      const sync = async () => {
        const current = await db.get("boards", board.id);
        if (!current || current.ownerId !== owner || current.pendingSync === false) return;
        try {
          await syncOne(current, !!navigator.locks);
        } catch (cause) {
          // The authoritative list will remove deleted boards. Never upload them again here.
          if (cause instanceof ApiError && cause.status === 404) return;
          throw cause;
        }
      };
      if (navigator.locks)
        await navigator.locks.request(
          lockName(board.storageId),
          { mode: "exclusive", ifAvailable: true },
          async (lock) => {
            if (lock) await sync();
          },
        );
      else await sync();
    }
  } catch {
    changed({ working: false, failed: true });
    return;
  }
  changed({ working: false, failed: false });
}

export function syncClosedBoards() {
  running ??= flush()
    .catch(() => changed({ working: false, failed: true }))
    .finally(() => {
      running = undefined;
      if (status.working) changed({ working: false, failed: false });
    });
  return running;
}

if (typeof document !== "undefined") {
  const start = () => void syncClosedBoards();
  window.addEventListener("online", start);
  document.addEventListener("cogore:player", start);
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) start();
  });
  start();
}
