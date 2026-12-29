import { useEffect, useRef, useState } from "react";

/** True when the OS or the in-app setting asks for reduced motion. */
export function motionReduced(): boolean {
  if (typeof window === "undefined") return true;
  return (
    document.documentElement.dataset.reducedMotion === "true" ||
    matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

/**
 * A number that counts from its last value to `target` in about 400 ms.
 * The first render and the server HTML show `target` itself, so no number waits on a
 * script. Reduced motion jumps to the end value.
 */
export function useCountUp(target: number, duration = 420): number {
  const [value, setValue] = useState(target);
  const shown = useRef(target);
  useEffect(() => {
    const from = shown.current;
    if (from === target || motionReduced()) {
      shown.current = target;
      setValue(target);
      return;
    }
    const start = performance.now();
    let frame = 0;
    const step = (now: number) => {
      const t = Math.min(1, (now - start) / duration);
      // Ease out: fast start, soft landing.
      const eased = 1 - (1 - t) ** 3;
      const next = Math.round(from + (target - from) * eased);
      shown.current = next;
      setValue(next);
      if (t < 1) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    // A new target starts from the number on screen now.
    return () => cancelAnimationFrame(frame);
  }, [target, duration]);
  return value;
}
