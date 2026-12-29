import { useCallback, useSyncExternalStore } from "react";

/**
 * The wide layout: the mission card and the side panel float beside the board. Tablets in
 * landscape, desktops, and phones held sideways (short and wide) use it. play.css uses the
 * same query.
 */
export const wideQuery = "(min-width: 900px), (min-width: 560px) and (max-height: 540px)";

/** True when the wide layout applies. */
export function useWide(): boolean {
  return useSyncExternalStore(
    useCallback((notify: () => void) => {
      const query = matchMedia(wideQuery);
      query.addEventListener("change", notify);
      return () => query.removeEventListener("change", notify);
    }, []),
    () => matchMedia(wideQuery).matches,
    () => true,
  );
}

/** Run speeds in the order the speed control steps through them. */
export const speeds = [1, 2, 4, 8, 16, 0.25, 0.5] as const;

export function nextSpeed(speed: number): number {
  const index = speeds.indexOf(speed as (typeof speeds)[number]);
  return speeds[(index + 1) % speeds.length] ?? 1;
}

/** One step slower or faster, from 0.25x to 16x (J and L keys). */
export function stepSpeed(speed: number, direction: -1 | 1): number {
  const ordered = [...speeds].sort((a, b) => a - b);
  const index = ordered.indexOf(speed as (typeof speeds)[number]);
  return ordered[Math.max(0, Math.min(ordered.length - 1, index + direction))] ?? 1;
}
