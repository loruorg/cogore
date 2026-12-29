import type { Random } from "./random.ts";

/** One input of a drill. The answer follows from the given values alone. */
export interface Given {
  label: string;
  value: number;
  /** Empty for a plain count or a ratio. */
  unit: string;
}
/** One set of numbers with its worked solution. */
export interface Draw {
  prompt: string;
  given: Given[];
  /** In `unit`. */
  answer: number;
  unit: string;
  /** Relative: 0.05 is 5 percent. */
  tolerance: number;
  /** The worked solution for these numbers. The last step states the answer. */
  steps: string[];
  /** The shortcut for doing it in the head. */
  anchor?: string;
}
export interface Drill {
  /** The file name in `bank/`. Permanent: review schedules use it. */
  id: string;
  title: string;
  /** A track ID of `packages/content/study/tracks.yaml`. */
  track: string;
  lessons: string[];
  /** Pure: the same seed gives the same draw. */
  generate(seed: number): Draw;
}

export const given = (label: string, value: number, unit = ""): Given => ({ label, value, unit });

/** Draws again until the answer has a sensible size. The loop is part of the seeded sequence. */
export function drawUntil(
  random: Random,
  make: (random: Random) => Draw,
  min: number,
  max: number,
) {
  for (let tries = 0; tries < 1000; tries++) {
    const draw = make(random);
    const size = Math.abs(draw.answer);
    if (size >= min && size <= max) return draw;
  }
  throw new Error("The drill has no draw in its range.");
}
