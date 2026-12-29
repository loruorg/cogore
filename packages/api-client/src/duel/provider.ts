import type { components } from "../generated";
import {
  DUEL_EVENT_BYTES,
  type DuelCommand,
  type DuelConnection,
  type DuelEvent,
} from "./contract";

export type DuelConnectionState = "offline" | "connecting" | "connected" | "closed";
export interface DuelProviderOptions {
  /** Call POST /v1/duels/queue with credentials and CSRF protection. */
  ticket(): Promise<components["schemas"]["DuelTicket"]>;
  onState?(state: DuelConnectionState): void;
  onEvent?(event: DuelEvent): void;
}
const eventTypes = new Set([
  "state",
  "queued",
  "matched",
  "ghost_offered",
  "started",
  "meters",
  "judging",
  "finished",
  "cancelled",
  "error",
]);

/** Transport reconnects use the same active queue. Commands are never replayed blindly. */
export function createDuelConnection(options: DuelProviderOptions): DuelConnection {
  let active = false;
  let generation = 0;
  let attempt = 0;
  let socket: WebSocket | undefined;
  let retry: ReturnType<typeof setTimeout> | undefined;
  let state: DuelConnectionState = "offline";
  const listeners = new Set<(event: DuelEvent) => void>();
  const setState = (next: DuelConnectionState) => {
    if (state !== next) {
      state = next;
      options.onState?.(next);
    }
  };
  const emit = (event: DuelEvent) => {
    options.onEvent?.(event);
    for (const listener of listeners) listener(event);
  };
  const schedule = () => {
    if (!active || retry !== undefined) return;
    setState("offline");
    retry = setTimeout(
      () => {
        retry = undefined;
        void open();
      },
      Math.min(30_000, 500 * 2 ** Math.min(attempt++, 6)),
    );
  };
  async function open() {
    if (!active) return;
    const current = ++generation;
    setState("connecting");
    try {
      const ticket = await options.ticket();
      if (!active || current !== generation) return;
      const url = new URL(ticket.url);
      if (!["ws:", "wss:"].includes(url.protocol)) throw new Error("Invalid duel URL.");
      url.searchParams.set("ticket", ticket.ticket);
      const connection = new WebSocket(url);
      socket = connection;
      connection.onopen = () => {
        if (!active || current !== generation) {
          connection.close();
          return;
        }
        attempt = 0;
        setState("connected");
      };
      connection.onmessage = ({ data }: MessageEvent<unknown>) => {
        if (!active || current !== generation) return;
        if (
          typeof data !== "string" ||
          new TextEncoder().encode(data).byteLength > DUEL_EVENT_BYTES
        ) {
          close();
          return;
        }
        let value: unknown;
        try {
          value = JSON.parse(data);
        } catch {
          close();
          return;
        }
        if (
          !value ||
          typeof value !== "object" ||
          !("type" in value) ||
          typeof value.type !== "string" ||
          !eventTypes.has(value.type) ||
          !("data" in value)
        ) {
          close();
          return;
        }
        const event = value as DuelEvent;
        emit(event);
        if (["finished", "cancelled", "error"].includes(event.type)) close();
      };
      connection.onclose = () => {
        if (current !== generation) return;
        socket = undefined;
        schedule();
      };
      connection.onerror = () => connection.close();
    } catch {
      if (active && current === generation) schedule();
    }
  }
  function close() {
    active = false;
    ++generation;
    clearTimeout(retry);
    retry = undefined;
    socket?.close();
    socket = undefined;
    setState("closed");
  }
  return {
    connect() {
      if (active) return;
      active = true;
      attempt = 0;
      void open();
    },
    send(command: DuelCommand) {
      if (!active || socket?.readyState !== WebSocket.OPEN) throw new Error("The duel is offline.");
      const body = JSON.stringify(command);
      if (new TextEncoder().encode(body).byteLength > 16_384)
        throw new Error("The duel command is too large.");
      socket.send(body);
    },
    close,
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}
