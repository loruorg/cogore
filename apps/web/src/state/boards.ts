import { createId, removeLocalBoard } from "@cogore/board";
import { ApiError, api, mutation, result } from "../lib/api";
import { localDB, type SavedBoard } from "./local";
import { getPlayer, loadPlayer } from "./player";

export async function boardAccount() {
  await loadPlayer();
  return getPlayer()?.id ?? (await (await localDB()).get("boardState", "account")) ?? null;
}

export async function createSavedBoard(title = "Untitled board", storageId?: string) {
  const id = createId();
  const board: SavedBoard = {
    id,
    storageId: storageId ?? id,
    title,
    ownerId: null,
    updatedAt: new Date().toISOString(),
  };
  await (await localDB()).put("boards", board);
  return board;
}

export async function defaultBoard() {
  const db = await localDB();
  const tx = db.transaction(["boards", "boardState"], "readwrite");
  const records = tx.objectStore("boards"),
    state = tx.objectStore("boardState");
  const id = await state.get("default");
  const old = id ? await records.get(id) : undefined;
  if (old && !old.ownerId) {
    await tx.done;
    return old;
  }
  // Only the first adoption can read the old, unlisted sandbox document.
  const next = createId();
  const board: SavedBoard = {
    id: next,
    storageId: id ? next : "sandbox-default",
    title: "Sandbox",
    ownerId: null,
    updatedAt: new Date().toISOString(),
  };
  await records.put(board);
  await state.put(board.id, "default");
  await tx.done;
  return board;
}

export async function savedBoards(ownerId: string | null, refresh = true) {
  const db = await localDB();
  if (ownerId && refresh) {
    const present = new Set<string>();
    let cursor: string | undefined;
    do {
      const page = result(
        await api.GET("/v1/boards", {
          params: { query: { cursor } },
        }),
      );
      for (const board of page.items) {
        if (board.kind !== "sandbox") continue;
        present.add(board.id);
        const tx = db.transaction("boards", "readwrite");
        const local = await tx.store.get(board.id);
        await tx.store.put({
          id: board.id,
          title:
            local?.ownerId === ownerId && local.pendingSync !== false ? local.title : board.title,
          ownerId: board.ownerId,
          updatedAt:
            local?.ownerId === ownerId && local.pendingSync !== false
              ? local.updatedAt
              : board.updatedAt,
          storageId: local?.ownerId === ownerId ? local.storageId : `${ownerId}:${board.id}`,
          pendingSync: local?.ownerId === ownerId ? local.pendingSync : false,
        });
        await tx.done;
      }
      cursor = page.nextCursor ?? undefined;
    } while (cursor);
    for (const old of await db.getAll("boards")) {
      if (old.ownerId === ownerId && !present.has(old.id)) {
        await db.delete("boards", old.id);
        void removeLocalBoard(old.storageId);
      }
    }
  }
  return (await db.getAll("boards"))
    .filter((board) => !board.ownerId || board.ownerId === ownerId)
    .sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
}

export async function findSavedBoard(id: string, ownerId: string | null) {
  if (!/^[0-9A-Za-z]{12}$/.test(id)) throw new Error("This board link is not valid.");
  const db = await localDB();
  const local = await db.get("boards", id);
  if (local && (!local.ownerId || local.ownerId === ownerId)) return local;
  if (!ownerId) throw new Error("Sign in to open this account board.");
  // A token confirms ownership before any cached document is opened.
  result(
    await api.POST("/v1/boards/{id}/token", {
      params: { path: { id }, header: mutation.params.header },
    }),
  );
  const board: SavedBoard = {
    id,
    storageId: `${ownerId}:${id}`,
    ownerId,
    title: "Saved board",
    updatedAt: new Date().toISOString(),
  };
  await db.put("boards", board);
  return board;
}

export async function deleteSavedBoard(board: SavedBoard) {
  if (board.ownerId) {
    const response = await api.DELETE("/v1/boards/{id}", {
      params: { path: { id: board.id }, header: mutation.params.header },
    });
    if (response.response.status !== 404) result(response);
  }
  const channel = new BroadcastChannel("cogore:boards");
  channel.postMessage({ removed: board.id });
  channel.close();
  document.dispatchEvent(new CustomEvent("cogore:board-removed", { detail: board.id }));
  await removeLocalBoard(board.storageId);
  await (await localDB()).delete("boards", board.id);
}

export function boardError(error: unknown) {
  if (error instanceof ApiError && [401, 403, 404].includes(error.status))
    return "This board is not available for this account.";
  return error instanceof Error ? error.message : "The board could not open. Try again.";
}
