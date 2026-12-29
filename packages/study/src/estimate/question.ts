import type { Draw } from "../drill/drill.ts";
import { type Random, seeded } from "../drill/random.ts";

export interface Question extends Pick<Draw, "prompt" | "given" | "unit" | "steps" | "answer"> {
  lesson: string;
  assumption: string;
  why: string;
}

export function problem(
  lesson: string,
  prompt: string,
  unit: string,
  assumption: string,
  why: string,
  draw: (random: Random) => Pick<Question, "given" | "steps" | "answer">,
) {
  return (seed: number): Question => ({
    lesson,
    prompt,
    unit,
    assumption,
    why,
    ...draw(seeded(seed)),
  });
}
