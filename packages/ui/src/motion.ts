export type MotionMode = "full" | "reduced";

/** Times are milliseconds. Springs use pixels, seconds, and mass 1. */
export const motion = {
  duration: {
    fast: 120,
    base: 180,
    slow: 280,
    scene: 420,
    energize: 280,
    pad: 90,
    crack: 160,
    hop: 90,
    probe: 120,
    count: 400,
  },
  stagger: { pad: 18, probe: 60, star: 120 },
  easing: {
    out: "cubic-bezier(0.16, 1, 0.3, 1)",
    inOut: "cubic-bezier(0.65, 0, 0.35, 1)",
    travel: "linear",
  },
  spring: {
    sheet: { stiffness: 420, damping: 40, mass: 1 },
    drag: { stiffness: 600, damping: 45, mass: 1 },
  },
  heatTimeConstant: 250,
  camera: { decay: 0.94, referenceFrame: 16.7, stopVelocity: 0.05 },
} as const;

export function motionDuration(name: keyof typeof motion.duration, mode: MotionMode): number {
  return mode === "reduced" ? 0 : motion.duration[name];
}

/**
 * Camera flight time: clamp(300 + 120 log2(1 + distance / viewport width), 300, 700) ms.
 * Pulse travel time T(latency) lives with the board traffic code, which knows the span.
 */
export function cameraFlightMs(distance: number, viewportWidth: number): number {
  return Math.min(
    700,
    300 + 120 * Math.log2(1 + Math.max(0, distance) / Math.max(1, viewportWidth)),
  );
}
