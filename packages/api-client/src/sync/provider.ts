import * as decoding from "lib0/decoding";
import * as encoding from "lib0/encoding";
import {
  Awareness,
  applyAwarenessUpdate,
  encodeAwarenessUpdate,
  removeAwarenessStates,
} from "y-protocols/awareness";
import * as sync from "y-protocols/sync";
import * as Y from "yjs";
import {
  AWARENESS_MESSAGE,
  type ConnectionState,
  FLUSH_ACK_MESSAGE,
  FLUSH_REQUEST_MESSAGE,
  ROOM_COMMAND_MESSAGE,
  ROOM_EVENT_MESSAGE,
  type RoomCommand,
  type RoomEvent,
  SYNC_LIMITS,
  SYNC_MESSAGE,
  type SyncProviderOptions,
} from "./contract";

/** Keep IndexedDB attached to this same document. Reconnect sends all missing edits. */
export function createSyncProvider(doc: Y.Doc, options: SyncProviderOptions) {
  const awareness = new Awareness(doc);
  let state: ConnectionState = "offline";
  let socket: WebSocket | undefined;
  let role: "editor" | "viewer" = "editor";
  let active = false;
  let destroyed = false;
  let generation = 0;
  let attempt = 0;
  let retry: ReturnType<typeof setTimeout> | undefined;
  let refresh: ReturnType<typeof setTimeout> | undefined;
  let pending: Promise<void> | undefined;
  let updateTimer: ReturnType<typeof setTimeout> | undefined;
  let presenceTimer: ReturnType<typeof setTimeout> | undefined;
  let queuedUpdates: Uint8Array[] = [];
  let flushId = 0;
  const barriers = new Map<
    number,
    { resolve(): void; reject(error: Error): void; timer: ReturnType<typeof setTimeout> }
  >();
  const rejectBarriers = (message: string) => {
    for (const barrier of barriers.values()) {
      clearTimeout(barrier.timer);
      barrier.reject(new Error(message));
    }
    barriers.clear();
  };
  const setState = (next: ConnectionState) => {
    if (state !== next) {
      state = next;
      options.onState(next);
    }
  };
  const send = (data: Uint8Array) => {
    if (socket?.readyState === WebSocket.OPEN) socket.send(new Uint8Array(data));
  };
  function flushUpdates() {
    clearTimeout(updateTimer);
    updateTimer = undefined;
    if (queuedUpdates.length === 0) return;
    const merged = Y.mergeUpdates(queuedUpdates);
    queuedUpdates = [];
    if (merged.byteLength > SYNC_LIMITS.updateBytes) {
      disconnect();
      setState("closed");
      return;
    }
    const encoder = encoding.createEncoder();
    encoding.writeVarUint(encoder, SYNC_MESSAGE);
    sync.writeUpdate(encoder, merged);
    send(encoding.toUint8Array(encoder));
  }
  const localUpdate = (update: Uint8Array, origin: unknown) => {
    if (origin === provider || role === "viewer" || !active) return;
    if (update.byteLength > SYNC_LIMITS.updateBytes) {
      disconnect();
      setState("closed");
      return;
    }
    if (socket?.readyState !== WebSocket.OPEN) return;
    queuedUpdates.push(update);
    if (updateTimer) return;
    updateTimer = setTimeout(flushUpdates, 40);
  };
  const presence = (
    { added, updated, removed }: { added: number[]; updated: number[]; removed: number[] },
    origin: unknown,
  ) => {
    if (origin === provider) return;
    // A connection can publish only its own awareness identity.
    if (![...added, ...updated, ...removed].includes(doc.clientID)) return;
    if (presenceTimer) return;
    presenceTimer = setTimeout(() => {
      presenceTimer = undefined;
      const encoder = encoding.createEncoder();
      encoding.writeVarUint(encoder, AWARENESS_MESSAGE);
      encoding.writeVarUint8Array(encoder, encodeAwarenessUpdate(awareness, [doc.clientID]));
      send(encoding.toUint8Array(encoder));
    }, 100);
  };
  const schedule = () => {
    if (!active || destroyed || retry) return;
    const base = Math.min(
      SYNC_LIMITS.reconnectMaximumMs,
      SYNC_LIMITS.reconnectInitialMs * 2 ** Math.min(attempt++, 6),
    );
    retry = setTimeout(
      () => {
        retry = undefined;
        void connect().catch(() => {});
      },
      Math.min(SYNC_LIMITS.reconnectMaximumMs, base * (0.8 + Math.random() * 0.4)),
    );
  };
  function disconnect() {
    active = false;
    rejectBarriers("The sync connection was closed.");
    generation++;
    clearTimeout(retry);
    clearTimeout(refresh);
    clearTimeout(updateTimer);
    clearTimeout(presenceTimer);
    updateTimer = undefined;
    presenceTimer = undefined;
    queuedUpdates = [];
    retry = undefined;
    refresh = undefined;
    const old = socket;
    socket = undefined;
    old?.close(1000);
    removeAwarenessStates(
      awareness,
      [...awareness.getStates().keys()].filter((id) => id !== doc.clientID),
      provider,
    );
    if (!destroyed) setState("offline");
  }
  async function connect() {
    if (destroyed) throw new Error("The sync provider is closed.");
    active = true;
    if (pending) return pending;
    if (socket?.readyState === WebSocket.OPEN) return;
    clearTimeout(retry);
    retry = undefined;
    rejectBarriers("The sync connection changed.");
    const current = ++generation;
    setState("connecting");
    pending = (async () => {
      try {
        const token = await options.token();
        if (!active || current !== generation) return;
        if (token.docId !== options.docId)
          throw new Error("The document token is for another board.");
        const expires = Date.parse(token.expiresAt);
        if (!Number.isFinite(expires) || expires <= Date.now())
          throw new Error("The document token has expired.");
        role = token.role;
        const url = new URL(token.url);
        if (url.search) throw new Error("The sync URL must not have a query.");
        const ws = new WebSocket(url, ["cogore.v1", token.token]);
        socket = ws;
        ws.binaryType = "arraybuffer";
        await new Promise<void>((resolve, reject) => {
          let opened = false;
          ws.onopen = () => {
            if (!active || current !== generation) {
              ws.close();
              resolve();
              return;
            }
            opened = true;
            attempt = 0;
            // Set connected only after the server sends its sync step 2.
            const encoder = encoding.createEncoder();
            encoding.writeVarUint(encoder, SYNC_MESSAGE);
            sync.writeSyncStep1(encoder, doc);
            send(encoding.toUint8Array(encoder));
            presence({ added: [doc.clientID], updated: [], removed: [] }, null);
            refresh = setTimeout(
              () => {
                if (!active || current !== generation) return;
                socket = undefined;
                ws.close(1000);
                clearTimeout(retry);
                retry = undefined;
                void connect().catch(() => {});
              },
              Math.max(1_000, expires - Date.now() - SYNC_LIMITS.tokenRefreshBeforeMs),
            );
            resolve();
          };
          ws.onmessage = (event: MessageEvent<ArrayBuffer>) => {
            if (!active || current !== generation || !(event.data instanceof ArrayBuffer)) return;
            try {
              const bytes = new Uint8Array(event.data);
              if (bytes[0] === FLUSH_ACK_MESSAGE) {
                if (bytes.length !== 6 || (bytes[5] !== 0 && bytes[5] !== 1))
                  throw new Error("Invalid flush acknowledgement.");
                const requestId = new DataView(
                  bytes.buffer,
                  bytes.byteOffset,
                  bytes.byteLength,
                ).getUint32(1);
                if (requestId === 0) throw new Error("Invalid flush request ID.");
                const barrier = barriers.get(requestId);
                if (barrier) {
                  clearTimeout(barrier.timer);
                  barriers.delete(requestId);
                  if (bytes[5] === 0) barrier.resolve();
                  else
                    barrier.reject(
                      new Error("Earlier edits are missing. Reconnect before another flush."),
                    );
                }
                return;
              }
              if (bytes[0] === ROOM_EVENT_MESSAGE) {
                if (bytes.length > 4 * 1024 * 1024) throw new Error("Room event is too large.");
                const value: unknown = JSON.parse(
                  new TextDecoder("utf-8", { fatal: true }).decode(bytes.subarray(1)),
                );
                if (
                  !value ||
                  typeof value !== "object" ||
                  !("type" in value) ||
                  typeof value.type !== "string"
                )
                  throw new Error("Invalid room event.");
                options.onRoomEvent?.(value as RoomEvent);
                return;
              }
              const decoder = decoding.createDecoder(bytes);
              while (decoding.hasContent(decoder)) {
                const type = decoding.readVarUint(decoder);
                if (type === SYNC_MESSAGE) {
                  const encoder = encoding.createEncoder();
                  encoding.writeVarUint(encoder, SYNC_MESSAGE);
                  const received = sync.readSyncMessage(decoder, encoder, doc, provider);
                  if (encoding.length(encoder) > 1 && role === "editor")
                    send(encoding.toUint8Array(encoder));
                  if (received === sync.messageYjsSyncStep2)
                    setState(role === "viewer" ? "read-only" : "connected");
                } else if (type === AWARENESS_MESSAGE)
                  applyAwarenessUpdate(awareness, decoding.readVarUint8Array(decoder), provider);
                else throw new Error("Unknown sync message.");
              }
            } catch {
              ws.close(1008, "Invalid sync message.");
            }
          };
          ws.onerror = () => {
            if (!opened) reject(new Error("The sync connection failed."));
          };
          ws.onclose = (event) => {
            if (!opened) reject(new Error("The sync connection closed."));
            if (current !== generation || !active) return;
            rejectBarriers("The sync connection was lost.");
            socket = undefined;
            clearTimeout(refresh);
            refresh = undefined;
            removeAwarenessStates(
              awareness,
              [...awareness.getStates().keys()].filter((id) => id !== doc.clientID),
              provider,
            );
            if (
              (event.code === 1008 && event.reason !== "Document permission expired.") ||
              event.code === 1009
            ) {
              active = false;
              setState("closed");
            } else {
              setState("offline");
              schedule();
            }
          };
        });
      } catch (error) {
        if (active && current === generation) {
          setState("offline");
          schedule();
        }
        throw error;
      }
    })().finally(() => {
      pending = undefined;
    });
    return pending;
  }
  const provider = {
    awareness,
    get state() {
      return state;
    },
    connect,
    disconnect,
    flush(): Promise<void> {
      if (
        !active ||
        state !== "connected" ||
        role !== "editor" ||
        socket?.readyState !== WebSocket.OPEN
      )
        return Promise.reject(new Error("Flush requires an editor connection."));
      flushUpdates();
      if (!active || socket?.readyState !== WebSocket.OPEN)
        return Promise.reject(new Error("The sync connection is closed."));
      flushId = (flushId + 1) >>> 0 || 1;
      const requestId = flushId;
      return new Promise<void>((resolve, reject) => {
        const timer = setTimeout(() => {
          barriers.delete(requestId);
          reject(new Error("Stored edit acknowledgement timed out."));
        }, SYNC_LIMITS.flushTimeoutMs);
        barriers.set(requestId, { resolve, reject, timer });
        const bytes = new Uint8Array(5);
        bytes[0] = FLUSH_REQUEST_MESSAGE;
        new DataView(bytes.buffer).setUint32(1, requestId);
        send(bytes);
      });
    },
    sendRoomCommand(command: RoomCommand) {
      if (socket?.readyState !== WebSocket.OPEN || role !== "editor")
        throw new Error("Room controls require an editor connection.");
      const json = new TextEncoder().encode(JSON.stringify(command));
      if (json.byteLength + 1 > 16_384) throw new Error("Room command is too large.");
      flushUpdates();
      if (socket?.readyState !== WebSocket.OPEN) throw new Error("The sync connection is closed.");
      const bytes = new Uint8Array(json.byteLength + 1);
      bytes[0] = ROOM_COMMAND_MESSAGE;
      bytes.set(json, 1);
      send(bytes);
    },
    destroy() {
      if (destroyed) return;
      disconnect();
      destroyed = true;
      doc.off("update", localUpdate);
      awareness.off("update", presence);
      awareness.destroy();
      setState("closed");
    },
  };
  doc.on("update", localUpdate);
  awareness.on("update", presence);
  return provider;
}
