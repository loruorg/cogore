import { type BoardModel, screenToWorld, worldToScreen } from "@cogore/board";
import { type RefObject, useEffect, useRef, useState } from "react";
import { followCamera, type Presence, readPresence, viewOf } from "./data";
import type { SyncProvider } from "./synced-board";

type Awareness = SyncProvider["awareness"];
export interface Peer {
  client: number;
  presence: Presence;
}

const IDLE_MS = 60_000;
const SEND_MS = 50;

/** The board element that the board engine draws into. */
function surfaceOf(wrapper: HTMLElement | null) {
  return wrapper?.querySelector<HTMLElement>(".board-surface") ?? null;
}

/**
 * Presence for one room board: this player's pointer and view go out at most 20 times
 * a second; other members' presence comes back. A member idle for 60 s drops out.
 */
export function usePresence({
  provider,
  model,
  wrapper,
  me,
  members,
}: {
  provider: SyncProvider | null;
  model: BoardModel | null;
  wrapper: RefObject<HTMLElement | null>;
  me: string;
  members: ReadonlySet<string>;
}) {
  const [peers, setPeers] = useState<Peer[]>([]);
  const seen = useRef(new Map<number, { at: number; key: string }>());
  // Other members.
  useEffect(() => {
    if (!provider) return;
    const awareness: Awareness = provider.awareness;
    const read = () => {
      const now = Date.now();
      const next: Peer[] = [];
      for (const [client, state] of awareness.getStates()) {
        if (client === awareness.clientID) continue;
        const presence = readPresence(state, members);
        if (!presence || presence.user === me) continue;
        const key = JSON.stringify(presence);
        const old = seen.current.get(client);
        if (!old || old.key !== key) seen.current.set(client, { at: now, key });
        if (now - (seen.current.get(client)?.at ?? now) < IDLE_MS) next.push({ client, presence });
      }
      setPeers(next);
    };
    read();
    awareness.on("change", read);
    const timer = setInterval(read, 5_000);
    return () => {
      awareness.off("change", read);
      clearInterval(timer);
    };
  }, [provider, me, members]);
  // This player.
  useEffect(() => {
    if (!provider || !model) return;
    const awareness: Awareness = provider.awareness;
    const surface = surfaceOf(wrapper.current);
    if (!surface) return;
    let pointer: Presence["pointer"] = null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let last = 0;
    const publish = () => {
      timer = undefined;
      last = performance.now();
      const state: Presence = {
        v: 1,
        user: me,
        pointer,
        view: viewOf(model.camera.peek(), surface.clientWidth, surface.clientHeight),
      };
      awareness.setLocalState(state);
    };
    const schedule = () => {
      if (timer) return;
      timer = setTimeout(publish, Math.max(0, SEND_MS - (performance.now() - last)));
    };
    const move = (event: PointerEvent) => {
      const rect = surface.getBoundingClientRect();
      const point = screenToWorld(
        { x: event.clientX - rect.left, y: event.clientY - rect.top },
        model.camera.peek(),
      );
      pointer = { x: Math.round(point.x), y: Math.round(point.y) };
      schedule();
    };
    const leave = () => {
      pointer = null;
      schedule();
    };
    surface.addEventListener("pointermove", move, { passive: true });
    surface.addEventListener("pointerleave", leave, { passive: true });
    const stopCamera = model.camera.subscribe(() => schedule());
    publish();
    return () => {
      clearTimeout(timer);
      surface.removeEventListener("pointermove", move);
      surface.removeEventListener("pointerleave", leave);
      stopCamera();
      awareness.setLocalState(null);
    };
  }, [provider, model, wrapper, me]);
  return peers;
}

/**
 * Follow one member's view. Esc, or any own pan, zoom or tap on the board, stops it.
 */
export function useFollow({
  model,
  wrapper,
  peers,
  following,
  stop,
}: {
  model: BoardModel | null;
  wrapper: RefObject<HTMLElement | null>;
  peers: readonly Peer[];
  following: string | null;
  stop: () => void;
}) {
  const view = peers.find((peer) => peer.presence.user === following)?.presence.view ?? null;
  const viewKey = view ? `${view.cx},${view.cy},${view.w},${view.h}` : "";
  const stopRef = useRef(stop);
  stopRef.current = stop;
  useEffect(() => {
    if (!following) return;
    const surface = surfaceOf(wrapper.current);
    const key = (event: KeyboardEvent) => {
      if (event.key === "Escape") stopRef.current();
    };
    const own = () => stopRef.current();
    window.addEventListener("keydown", key);
    surface?.addEventListener("pointerdown", own, { passive: true });
    surface?.addEventListener("wheel", own, { passive: true });
    return () => {
      window.removeEventListener("keydown", key);
      surface?.removeEventListener("pointerdown", own);
      surface?.removeEventListener("wheel", own);
    };
  }, [following, wrapper]);
  useEffect(() => {
    void viewKey;
    const surface = surfaceOf(wrapper.current);
    if (!following || !view || !model || !surface) return;
    model.camera.value = followCamera(view, surface.clientWidth, surface.clientHeight);
  }, [following, viewKey, model, wrapper, view]);
}

/** Other members' pointers over the board, each with the member's handle. */
export function Cursors({
  model,
  wrapper,
  peers,
  handles,
}: {
  model: BoardModel;
  wrapper: RefObject<HTMLElement | null>;
  peers: readonly Peer[];
  handles: ReadonlyMap<string, string>;
}) {
  const [, setTick] = useState(0);
  useEffect(() => model.camera.subscribe(() => setTick((value) => value + 1)), [model]);
  const surface = surfaceOf(wrapper.current);
  const outer = wrapper.current?.getBoundingClientRect();
  const inner = surface?.getBoundingClientRect();
  if (!surface || !outer || !inner) return null;
  const camera = model.camera.peek();
  return (
    <div
      className="room-cursors"
      aria-hidden="true"
      style={{
        insetInlineStart: `${inner.left - outer.left}px`,
        insetBlockStart: `${inner.top - outer.top}px`,
        inlineSize: `${inner.width}px`,
        blockSize: `${inner.height}px`,
      }}
    >
      {peers.flatMap(({ client, presence }) => {
        if (!presence.pointer) return [];
        const point = worldToScreen(presence.pointer, camera);
        if (point.x < -24 || point.y < -24 || point.x > inner.width || point.y > inner.height)
          return [];
        return [
          <span
            key={client}
            className="room-cursor"
            style={{ transform: `translate(${point.x}px, ${point.y}px)` }}
          >
            <svg viewBox="0 0 16 16" focusable="false" aria-hidden="true">
              <path d="M1 1V11L4 8L7 11L9 9L6 6Z" />
            </svg>
            <span className="room-cursor-name">{handles.get(presence.user) ?? ""}</span>
          </span>,
        ];
      })}
    </div>
  );
}
