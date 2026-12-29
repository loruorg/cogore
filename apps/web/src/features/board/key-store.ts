import { type KeyOverrides, overridesFrom } from "@cogore/board";
import { useEffect, useState, useSyncExternalStore } from "react";
import { readSettings, type Settings } from "../../state/local";

/**
 * The player's key overrides from the device settings (synced for accounts). One copy for
 * the page: the board reads it on every key press, and settings changes update it.
 */
let current: KeyOverrides = {};
let started = false;
const listeners = new Set<() => void>();

function update(settings: Settings | undefined) {
  current = overridesFrom(settings?.prefs.keyBindings);
  for (const listener of listeners) listener();
}
function start() {
  if (started || typeof document === "undefined") return;
  started = true;
  void readSettings()
    .then(update)
    .catch(() => {});
  document.addEventListener("cogore:settings", (event) =>
    update((event as CustomEvent<Settings>).detail),
  );
}

export function keyOverrides(): KeyOverrides {
  start();
  return current;
}

export function useKeyOverrides(): KeyOverrides {
  return useSyncExternalStore(
    (listener) => {
      start();
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => current,
    () => current,
  );
}

/** Cmd is the command key on Apple systems. Ctrl is the command key elsewhere. */
export function isMac(): boolean {
  return typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);
}

/** False on the server and in the first render, so the HTML matches. */
export function useMac(): boolean {
  const [mac, setMac] = useState(false);
  useEffect(() => setMac(isMac()), []);
  return mac;
}

type LayoutMap = ReadonlyMap<string, string>;
let layout: Promise<LayoutMap | null> | undefined;

/** The keyboard layout map where the browser has one (Chromium), else null. */
export function useLayoutMap(): LayoutMap | null {
  const [map, setMap] = useState<LayoutMap | null>(null);
  useEffect(() => {
    const keyboard = (
      navigator as Navigator & { keyboard?: { getLayoutMap?: () => Promise<LayoutMap> } }
    ).keyboard;
    layout ??= keyboard?.getLayoutMap
      ? keyboard.getLayoutMap().catch(() => null)
      : Promise.resolve(null);
    let live = true;
    void layout.then((value) => {
      if (live) setMap(value);
    });
    return () => {
      live = false;
    };
  }, []);
  return map;
}
