import type { components } from "../generated";

export type RoomCommand = components["schemas"]["RoomCommand"];
export type RoomEvent = components["schemas"]["RoomEvent"];

/** Binary message types. Values 0 and 1 follow y-protocols. */
export const SYNC_MESSAGE = 0;
export const AWARENESS_MESSAGE = 1;
export const ROOM_EVENT_MESSAGE = 4;
export const ROOM_COMMAND_MESSAGE = 5;
export const FLUSH_REQUEST_MESSAGE = 6;
export const FLUSH_ACK_MESSAGE = 7;
export type FlushRequest = components["schemas"]["FlushRequest"];
export type FlushAck = components["schemas"]["FlushAck"];

export const SYNC_LIMITS = {
  updateBytes: 256 * 1024,
  documentBytes: 2 * 1024 * 1024,
  updatesPerSecond: 50,
  tokenLifetimeMs: 10 * 60 * 1000,
  tokenRefreshBeforeMs: 60 * 1000,
  flushTimeoutMs: 10_000,
  reconnectInitialMs: 500,
  reconnectMaximumMs: 30_000,
} as const;

export type ConnectionState = "offline" | "connecting" | "connected" | "read-only" | "closed";

export interface DocumentToken {
  token: string;
  docId: string;
  role: "editor" | "viewer";
  expiresAt: string;
  url: string;
}

export interface SyncProviderOptions {
  docId: string;
  /** Obtain a new token before expiry and after reconnect. */
  token: () => Promise<DocumentToken>;
  onState: (state: ConnectionState) => void;
  onRoomEvent?: (event: RoomEvent) => void;
}

export interface SyncProvider {
  connect(): Promise<void>;
  disconnect(): void;
  flush(): Promise<void>;
  sendRoomCommand(command: RoomCommand): void;
  destroy(): void;
  readonly state: ConnectionState;
}
