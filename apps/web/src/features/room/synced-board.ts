import { createSyncProvider, type RoomEvent } from "@cogore/api-client/sync";
import { type BoardModel, createDocument } from "@cogore/board";
import { useEffect, useRef, useState } from "react";
import type { ApiTypes } from "../../lib/api";

type BoardDoc = ReturnType<typeof createDocument>;

/**
 * An empty document of the board engine's own Yjs build. The web app has no direct Yjs
 * dependency, so it takes the class from a document that the engine makes.
 */
export function emptyDocument(): BoardDoc {
  const template = createDocument();
  const Doc = template.constructor as new () => BoardDoc;
  template.destroy();
  return new Doc();
}

export type SyncState = "offline" | "connecting" | "connected" | "read-only" | "closed";
export type SyncProvider = ReturnType<typeof createSyncProvider>;

/**
 * One server board document, live. The model is made only after the first server sync,
 * so the board engine never repairs an empty document and sends that repair to others.
 */
export function useSyncedBoard({
  docId,
  token,
  makeModel,
  onRoomEvent,
}: {
  docId: string | null;
  token: () => Promise<ApiTypes["SyncToken"]>;
  makeModel: (doc: BoardDoc) => BoardModel | null;
  onRoomEvent?: (event: RoomEvent) => void;
}) {
  const [state, setState] = useState<SyncState>("offline");
  const [model, setModel] = useState<BoardModel | null>(null);
  const [provider, setProvider] = useState<SyncProvider | null>(null);
  const [failed, setFailed] = useState(false);
  const latest = useRef({ token, makeModel, onRoomEvent });
  latest.current = { token, makeModel, onRoomEvent };
  useEffect(() => {
    if (!docId) return;
    const doc = emptyDocument();
    let made: BoardModel | null = null;
    let closed = false;
    setFailed(false);
    const sync = createSyncProvider(doc, {
      docId,
      token: () => latest.current.token(),
      onRoomEvent: (event) => latest.current.onRoomEvent?.(event),
      onState: (next) => {
        if (closed) return;
        setState(next);
        if ((next === "connected" || next === "read-only") && !made) {
          try {
            made = latest.current.makeModel(doc);
            if (made) made.editingEnabled.value = next === "connected";
            setModel(made);
          } catch {
            setFailed(true);
          }
        }
        if (made) made.editingEnabled.value = next === "connected";
      },
    });
    setProvider(sync);
    sync.connect().catch(() => {});
    return () => {
      closed = true;
      sync.destroy();
      made?.destroy();
      doc.destroy();
      setModel(null);
      setProvider(null);
      setState("offline");
    };
  }, [docId]);
  return { state, model, provider, failed };
}
