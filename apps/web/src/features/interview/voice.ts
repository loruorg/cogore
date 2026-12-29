import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { soundOn } from "../../lib/sound";
import type { Clips } from "./data";

const cacheName = "cogore-interview-voice";
const urlOf = (hash: string) => `https://cdn.cogore.com/voice/${hash}.webm`;
const downloads = new Map<string, Promise<Blob>>();
async function clip(hash: string) {
  const url = urlOf(hash);
  const cache = await globalThis.caches?.open(cacheName).catch(() => undefined);
  const hit = await cache?.match(url).catch(() => undefined);
  if (hit) return hit.blob();
  const response = await fetch(url, { credentials: "omit", referrerPolicy: "no-referrer" });
  if (!response.ok) throw new Error("Voice unavailable");
  await cache?.put(url, response.clone()).catch(() => undefined);
  return response.blob();
}
function download(hash: string) {
  const pending = downloads.get(hash);
  if (pending) return pending;
  const next = clip(hash).finally(() => downloads.delete(hash));
  downloads.set(hash, next);
  return next;
}

const subscribe = (fn: () => void) => {
  document.addEventListener("cogore:sound", fn);
  window.addEventListener("storage", fn);
  return () => {
    document.removeEventListener("cogore:sound", fn);
    window.removeEventListener("storage", fn);
  };
};

// Prefetch this visit's questions. A full disk or a network error leaves captions intact.
export function useClips(groups: readonly Clips[], on: boolean) {
  const [ready, setReady] = useState(false);
  const hashes = [...new Set(groups.flatMap((group) => Object.values(group)))].join(",");
  useEffect(() => {
    setReady(false);
    if (!hashes || !on || !globalThis.caches) return;
    let active = true;
    const pending = hashes.split(",");
    const load = async () => {
      while (active && pending.length) {
        const hash = pending.shift();
        if (hash) await download(hash);
      }
    };
    void Promise.all(Array.from({ length: 4 }, load))
      .then(async () => {
        if (!active) return;
        const cache = await caches.open(cacheName);
        const saved = new Set((await cache.keys()).map((request) => request.url));
        if (active) setReady(hashes.split(",").every((hash) => saved.has(urlOf(hash))));
      })
      .catch(() => {
        if (active) setReady(false);
      });
    return () => {
      active = false;
    };
  }, [hashes, on]);
  return ready;
}

export function useVoice() {
  const on = useSyncExternalStore(subscribe, soundOn, () => true);
  const [playing, setPlaying] = useState<string>();
  const [failed, setFailed] = useState(false);
  const player = useRef<HTMLAudioElement | null>(null);
  const sequence = useRef(0);
  const stop = useCallback(() => {
    sequence.current++;
    const audio = player.current;
    if (audio) {
      audio.onended = null;
      audio.onerror = null;
      audio.pause();
      if (audio.src.startsWith("blob:")) URL.revokeObjectURL(audio.src);
      audio.removeAttribute("src");
    }
    setPlaying(undefined);
    setFailed(false);
  }, []);
  const play = useCallback(
    (hash?: string) => {
      stop();
      if (!hash || !soundOn() || document.hidden) return;
      const current = sequence.current;
      const audio = player.current ?? new Audio();
      player.current = audio;
      const fail = () => {
        if (current !== sequence.current) return;
        stop();
        setFailed(true);
      };
      void download(hash)
        .then(async (blob) => {
          if (current !== sequence.current || !soundOn() || document.hidden) return;
          audio.src = URL.createObjectURL(blob);
          audio.onended = stop;
          audio.onerror = fail;
          await audio.play();
          if (current === sequence.current) setPlaying(hash);
        })
        .catch(fail);
    },
    [stop],
  );
  useEffect(() => {
    if (!on) stop();
    const hide = () => {
      if (document.hidden) stop();
    };
    document.addEventListener("visibilitychange", hide);
    return () => {
      document.removeEventListener("visibilitychange", hide);
      stop();
    };
  }, [on, stop]);
  return { play, stop, on, playing, failed };
}
export type Voice = ReturnType<typeof useVoice>;
