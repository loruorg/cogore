import type { LabEnv } from "../lab";

/**
 * A frame loop that runs only while the stage is on screen and the tab is visible. `draw`
 * gets the seconds since the last frame (at most 0.05) and the total running time. In calm
 * mode it draws one frame and stops: the caller shows an end state.
 */
export function loop(stage: Element, env: LabEnv, draw: (step: number, time: number) => void) {
  let frame = 0;
  let last = 0;
  let time = 0;
  let seen = false;
  let playing = true;
  const tick = (now: number) => {
    const step = last ? Math.min(0.05, (now - last) / 1000) : 0;
    last = now;
    time += step;
    draw(step, time);
    if (playing && seen && !env.signal.aborted && !document.hidden)
      frame = requestAnimationFrame(tick);
  };
  const update = () => {
    cancelAnimationFrame(frame);
    last = 0;
    if (!seen || !playing || document.hidden || env.signal.aborted) return;
    if (env.calm) draw(0, time);
    else frame = requestAnimationFrame(tick);
  };
  const observer = new IntersectionObserver(([entry]) => {
    seen = entry?.isIntersecting ?? false;
    update();
  });
  observer.observe(stage);
  document.addEventListener("lab:motion", update, { signal: env.signal });
  document.addEventListener("visibilitychange", update, { signal: env.signal });
  env.signal.addEventListener("abort", () => {
    cancelAnimationFrame(frame);
    observer.disconnect();
  });
  return {
    play(value: boolean) {
      playing = value;
      update();
    },
    /** Draw once now, for a change while the loop is paused. */
    once: () => draw(0, time),
  };
}

export const clamp = (value: number, low: number, high: number) =>
  Math.min(high, Math.max(low, value));
export const mix = (from: number, to: number, share: number) => from + (to - from) * share;
/** Moves `value` toward `goal` at a rate that does not depend on the frame rate. */
export const approach = (value: number, goal: number, step: number, rate = 10) =>
  goal + (value - goal) * Math.exp(-rate * step);

/** The same numbers for the same seed, so a lab always tells the same story. */
export function random(seed: number) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let bits = Math.imul(state ^ (state >>> 15), 1 | state);
    bits = (bits + Math.imul(bits ^ (bits >>> 7), 61 | bits)) ^ bits;
    return ((bits ^ (bits >>> 14)) >>> 0) / 4294967296;
  };
}
