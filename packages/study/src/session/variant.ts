import type { Drill } from "../drill/drill.ts";

/** Different seeds can pick the same inputs from a short list. */
export function freshDraw(drill: Drill, seed: number, missedSeed?: number) {
  let draw = drill.generate(seed);
  if (missedSeed === undefined) return draw;
  const previous = JSON.stringify(drill.generate(missedSeed).given);
  for (let attempt = 1; attempt <= 8 && JSON.stringify(draw.given) === previous; attempt++)
    draw = drill.generate(seed + attempt);
  return draw;
}
