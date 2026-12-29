import type { components } from "../generated";

export type DuelEvent = components["schemas"]["DuelEvent"];
export type DuelCommand = components["schemas"]["DuelCommand"];
export type RoomEvent = components["schemas"]["RoomEvent"];
export type RoomCommand = components["schemas"]["RoomCommand"];

/** A legal board can have 1,500 links with 128-byte IDs. */
export const DUEL_EVENT_BYTES = 2 * 1024 * 1024;

export interface DuelConnection {
  connect(): void;
  send(command: DuelCommand): void;
  close(): void;
  subscribe(listener: (event: DuelEvent) => void): () => void;
}
