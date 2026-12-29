import { useEffect, useRef, useState } from "react";
import { localDB } from "../../state/local";
import { loadPlayer, usePlayer, useSignInCompletion } from "../../state/player";
import {
  completionIsHeld,
  listenForCompletion,
  withSignInLock,
} from "../../state/signin-completion";

/** A saved device owner enables local play only. Each upload checks the live account. */
export function useChallengeOwner(): {
  ownerId: string | null;
  held: boolean;
  deviceOnly: boolean;
  ready: boolean;
} {
  const player = usePlayer();
  const playerId = player?.id;
  const held = useSignInCompletion();
  const sawLiveOwner = useRef(false);
  const [deviceOnly, setDeviceOnly] = useState(false);
  const [ready, setReady] = useState(false);
  if (player) sawLiveOwner.current = true;
  const [cached, setCached] = useState<{ ownerId: string | null; held: boolean }>({
    ownerId: null,
    held: false,
  });
  useEffect(() => {
    if (held) setCached({ ownerId: null, held: true });
    let active = true;
    let generation = 0;
    const refresh = () => {
      const captured = ++generation;
      if (!navigator.locks) {
        setDeviceOnly(true);
        setCached({ ownerId: null, held: false });
        setReady(true);
        return;
      }
      void loadPlayer()
        .then(() =>
          withSignInLock(async () => {
            const held = await completionIsHeld();
            const saved: unknown = held
              ? null
              : await (await localDB()).get("boardState", "account");
            if (playerId && !held && saved !== playerId) return;
            if (active && captured === generation) {
              setCached({ ownerId: typeof saved === "string" ? saved : null, held });
              setReady(true);
            }
          }),
        )
        .catch(() => {
          if (active && captured === generation) {
            setCached({ ownerId: null, held: false });
            setReady(true);
          }
        });
    };
    refresh();
    const stop = listenForCompletion(refresh);
    window.addEventListener("online", refresh);
    return () => {
      active = false;
      generation++;
      stop();
      window.removeEventListener("online", refresh);
    };
  }, [playerId, held]);
  const lockedOut = held || cached.held || typeof navigator === "undefined" || !navigator.locks;
  return {
    ownerId: lockedOut ? null : (player?.id ?? (sawLiveOwner.current ? null : cached.ownerId)),
    held: held || cached.held,
    deviceOnly,
    ready,
  };
}
