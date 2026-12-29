import type { BoardSnapshot } from "@cogore/schema";
import { clearDocument, IndexeddbPersistence, storeState } from "y-indexeddb";
import * as Y from "yjs";
import { createDocument, IMPORT, importDocument, roots } from "./document";
import { assertDocumentIds } from "./integrity";
import type { BoardFile, BoardMeta } from "./schema";

const INVALID_CACHED_BOARD = "This saved board has invalid IDs and cannot open.";

/** Read before y-indexeddb appends its initial update. Never repair stored input here. */
async function checkStoredIds(name: string): Promise<void> {
  const database = await new Promise<IDBDatabase | undefined>((resolve, reject) => {
    const request = indexedDB.open(name);
    let missing = false;
    request.onupgradeneeded = () => {
      missing = true;
      request.transaction?.abort();
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => (missing ? resolve(undefined) : reject(request.error));
  });
  if (!database) return;
  const doc = new Y.Doc();
  try {
    if (!database.objectStoreNames.contains("updates")) return;
    const updates = await new Promise<Uint8Array[]>((resolve, reject) => {
      const transaction = database.transaction("updates", "readonly");
      const request = transaction.objectStore("updates").getAll();
      transaction.oncomplete = () => resolve(request.result);
      transaction.onabort = () => reject(transaction.error);
      transaction.onerror = () => reject(transaction.error);
    });
    for (const update of updates) Y.applyUpdate(doc, update);
    assertDocumentIds(doc);
  } catch (cause) {
    throw new TypeError(INVALID_CACHED_BOARD, { cause });
  } finally {
    database.close();
    doc.destroy();
  }
}

export async function openLocalBoard(
  id: string,
  initial?: BoardSnapshot,
  metadata: Partial<BoardMeta> = {},
  seed = true,
  seedFrom?: () => Promise<BoardFile | undefined>,
) {
  const open = () => openBoardDocument(id, initial, metadata, seed, seedFrom);
  // Serialize first-time seeding in tabs which open the same local board.
  return typeof navigator !== "undefined" && navigator.locks
    ? navigator.locks.request(`cogore:board:${id}:open`, open)
    : open();
}

async function openBoardDocument(
  id: string,
  initial: BoardSnapshot | undefined,
  metadata: Partial<BoardMeta>,
  seed: boolean,
  seedFrom?: () => Promise<BoardFile | undefined>,
) {
  const name = `cogore:board:${id}`;
  await checkStoredIds(name);
  const doc = new Y.Doc();
  const persistence = new IndexeddbPersistence(name, doc);
  try {
    await persistence.whenSynced;
    try {
      assertDocumentIds(doc);
    } catch (cause) {
      throw new TypeError(INVALID_CACHED_BOARD, { cause });
    }
    const { meta, nodes, links } = roots(doc);
    if (seed && !meta.has("schema")) {
      // An incomplete stored document must never receive a second initial board.
      if (meta.size || nodes.size || links.size) throw new TypeError(INVALID_CACHED_BOARD);
      const source = await seedFrom?.();
      const initialDoc = source ? importDocument(source) : createDocument(initial, metadata);
      try {
        Y.applyUpdate(doc, Y.encodeStateAsUpdate(initialDoc), IMPORT);
        await storeState(persistence, true);
      } finally {
        initialDoc.destroy();
      }
    }
  } catch (cause) {
    try {
      await persistence.destroy();
    } finally {
      doc.destroy();
    }
    throw cause;
  }
  let closing: Promise<void> | undefined;
  return {
    doc,
    save: () => storeState(persistence, true),
    destroy() {
      closing ??= (async () => {
        try {
          await storeState(persistence, true);
        } catch (error) {
          // Deletion in another tab closes the database through versionchange.
          if (!(error instanceof DOMException && error.name === "InvalidStateError")) throw error;
        } finally {
          try {
            await persistence.destroy();
          } finally {
            doc.destroy();
          }
        }
      })();
      return closing;
    },
  };
}

export function removeLocalBoard(id: string) {
  return clearDocument(`cogore:board:${id}`);
}

/** Preserve CRDT identities, notes, and routes when a guest board is claimed. */
export function syncUpdate(doc: Y.Doc): string {
  const bytes = Y.encodeStateAsUpdateV2(doc);
  let text = "";
  for (const byte of bytes) text += String.fromCharCode(byte);
  return btoa(text).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}
