export const hapticPatterns = {
  land: [10],
  connect: [8],
  cut: [14],
  failure: [12, 40, 12],
  pass: [8, 30, 8, 30, 16],
} as const;
export type HapticEvent = keyof typeof hapticPatterns;
export type HapticCause = "player" | "simulation";

export interface HapticDevice {
  now(): number;
  vibrate(pattern: number[]): boolean;
}

export function createHaptics(device: HapticDevice) {
  let enabled = true;
  let last = Number.NEGATIVE_INFINITY;
  return {
    setEnabled(value: boolean) {
      enabled = value;
    },
    play(event: HapticEvent, cause: HapticCause): boolean {
      if (!enabled || cause !== "player") return false;
      const now = device.now();
      if (now - last < 250) return false;
      if (!device.vibrate([...hapticPatterns[event]])) return false;
      last = now;
      return true;
    },
  };
}

const device = createHaptics({
  now: () => performance.now(),
  vibrate: (pattern) => typeof navigator !== "undefined" && !!navigator.vibrate?.(pattern),
});
export const setHapticsEnabled = device.setEnabled;
/** Call only at the result of the stated player action. Passive run events use simulation. */
export const haptic = device.play;
