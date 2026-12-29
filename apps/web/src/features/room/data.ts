import type { ApiTypes } from "../../lib/api";

export type Room = ApiTypes["Room"];
export type RoomMember = ApiTypes["RoomMember"];
export type ChatMessage = ApiTypes["ChatMessage"];

const ROOM_ID = /^[A-Za-z0-9_-]{1,64}$/;

/** `/room/{id}` gives the id; `/room` gives null. */
export function roomIdFrom(pathname: string): string | null {
  const match = /^\/room\/([^/]+)\/?$/.exec(pathname);
  const id = match?.[1] ? decodeURIComponent(match[1]) : "";
  return ROOM_ID.test(id) ? id : null;
}

/** The invite code from `#invite=...`. The API makes 43-character codes. */
export function inviteFrom(hash: string): string | null {
  const code = new URLSearchParams(hash.replace(/^#/, "")).get("invite") ?? "";
  return /^[A-Za-z0-9_-]{43}$/.test(code) ? code : null;
}

/**
 * What one member shares on the room socket: the pointer and the visible part of the
 * board, both in board units. No other data goes into presence.
 */
export interface Presence {
  v: 1;
  user: string;
  pointer: { x: number; y: number } | null;
  view: { cx: number; cy: number; w: number; h: number } | null;
}

const finite = (value: unknown): value is number =>
  typeof value === "number" && Number.isFinite(value) && Math.abs(value) < 1e7;

/**
 * Presence from another client, or null. The sync server binds presence to the
 * connection's account and room membership. The page still shows it only for a current
 * member and uses the member's handle from the room, never a name from presence.
 */
export function readPresence(value: unknown, members: ReadonlySet<string>): Presence | null {
  if (!value || typeof value !== "object") return null;
  const state = value as Record<string, unknown>;
  if (state.v !== 1 || typeof state.user !== "string" || !members.has(state.user)) return null;
  const pointer = state.pointer as Record<string, unknown> | null | undefined;
  const view = state.view as Record<string, unknown> | null | undefined;
  return {
    v: 1,
    user: state.user,
    pointer:
      pointer && finite(pointer.x) && finite(pointer.y) ? { x: pointer.x, y: pointer.y } : null,
    view:
      view &&
      finite(view.cx) &&
      finite(view.cy) &&
      finite(view.w) &&
      finite(view.h) &&
      view.w > 0 &&
      view.h > 0
        ? { cx: view.cx, cy: view.cy, w: view.w, h: view.h }
        : null,
  };
}

export interface Camera {
  x: number;
  y: number;
  zoom: number;
}

/** The part of the board that a camera shows on a host of this size, in board units. */
export function viewOf(camera: Camera, width: number, height: number) {
  return {
    cx: (width / 2 - camera.x) / camera.zoom,
    cy: (height / 2 - camera.y) / camera.zoom,
    w: width / camera.zoom,
    h: height / camera.zoom,
  };
}

/** A camera that shows the leader's view on this host: same center, all of it in view. */
export function followCamera(
  view: NonNullable<Presence["view"]>,
  width: number,
  height: number,
): Camera {
  const zoom = Math.max(0.1, Math.min(4, width / view.w, height / view.h));
  return { x: width / 2 - view.cx * zoom, y: height / 2 - view.cy * zoom, zoom };
}

/** Chat in time order, one copy per message; a newer copy (status change) wins. */
export function mergeChat(old: readonly ChatMessage[], add: readonly ChatMessage[]) {
  const byId = new Map(old.map((message) => [message.id, message]));
  for (const message of add) byId.set(message.id, message);
  return [...byId.values()].sort(
    (a, b) => a.createdAt.localeCompare(b.createdAt) || a.id.localeCompare(b.id),
  );
}

export const CHAT_MAX = 2000;
export const TITLE_MAX = 80;
