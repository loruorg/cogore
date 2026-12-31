import { sound } from "./sound";

/** Milliseconds between two notes. */
const gap = 240;

/**
 * The quiet melody of something that runs. Each call reports its strain, 0 to 1: the notes are
 * high and light near 0 and get low and dull near 1.
 */
export function flowSound() {
  let next = 0;
  return (strain: number) => {
    const now = performance.now();
    if (now < next) return;
    next = now + gap;
    sound("flow", { value: strain });
  };
}
