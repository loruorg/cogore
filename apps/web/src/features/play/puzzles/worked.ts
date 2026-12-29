import type { BuiltLevel, LevelText, PlayerAnswer, WorkedStep } from "@cogore/schema";
import { secondsPer } from "./scale";

type OrderPuzzle = NonNullable<BuiltLevel["spec"]["orderPuzzle"]>;

/** Signs for the worked steps. Word operations (ceiling, log) use message keys instead. */
export const operationSigns: Record<string, string> = {
  multiply: "×",
  divide: "÷",
  add: "+",
  subtract: "−",
  power: "^",
};

/**
 * The time of each step, in seconds, when the level gives one time per step (the latency
 * ladder). Null when one step has no time: then the order has no time scale.
 */
export function stepSeconds(puzzle: OrderPuzzle): Map<string, number> | null {
  const out = new Map<string, number>();
  for (const step of puzzle.steps) {
    const item = puzzle.consequences.find((entry) => entry.textKey === step);
    const per = item ? secondsPer(item.unit) : null;
    if (!item || per === null || !(item.result > 0)) return null;
    out.set(step, item.result * per);
  }
  return out;
}

/** The worked line of each step, when the level writes one per step. */
export function stepNotes(puzzle: OrderPuzzle, words: LevelText): Map<string, string> {
  const out = new Map<string, string>();
  for (const step of puzzle.steps) {
    const text = words.worked[step];
    if (text && puzzle.consequences.some((item) => item.textKey === step)) out.set(step, text);
  }
  return out;
}

/** Worked steps that are not one line per step: a sum or a ratio for the whole order. */
export function orderTerms(puzzle: OrderPuzzle): WorkedStep[] {
  return puzzle.consequences.filter((item) => !puzzle.steps.includes(item.textKey));
}

/** The accepted order that is closest to the player's order (most cards in place). */
export function closestSolution(puzzle: OrderPuzzle, steps: readonly string[]): string[] {
  let best = puzzle.solution;
  let bestScore = -1;
  for (const solution of [puzzle.solution, ...puzzle.alternativeSolutions]) {
    const score = solution.filter((step, index) => steps[index] === step).length;
    if (score > bestScore) {
      best = solution;
      bestScore = score;
    }
  }
  return [...best];
}

/** Result of a checked order: the order to show and, per step, the player's place. */
export function orderResult(puzzle: OrderPuzzle, steps: readonly string[], pass: boolean) {
  const shown = pass ? [...steps] : closestSolution(puzzle, steps);
  return {
    shown,
    marks: new Map(
      shown.map((step, index) => {
        const was = steps.indexOf(step);
        return [step, { right: was === index, was: was + 1 }] as const;
      }),
    ),
  };
}

/** Marks on the player's own order: right where the closest solution has the same step. */
export function playerMarks(puzzle: OrderPuzzle, steps: readonly string[]) {
  const best = closestSolution(puzzle, steps);
  return new Map(steps.map((step, index) => [step, { right: best[index] === step }] as const));
}

/**
 * The parts of a sum as shares of its total, for a stacked bar. Null when the step is not a
 * sum of positive terms.
 */
export function sumShares(step: WorkedStep): number[] | null {
  if (step.operation !== "add" || step.operands.length < 2) return null;
  if (step.operands.some((value) => !(value > 0))) return null;
  const total = step.operands.reduce((sum, value) => sum + value, 0);
  return step.operands.map((value) => value / total);
}

/** True when the player's checked answer matches this Choose option. */
export const chosen = (answer: PlayerAnswer | null | undefined, option: string) =>
  answer?.type === "choose" && answer.option === option;
