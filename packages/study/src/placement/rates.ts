import type { Question } from "../lesson/schema.ts";

/** What the learner did: a right answer, a wrong one, or "I do not know". */
export type Outcome = "right" | "wrong" | "unsure";

/**
 * How often an answer misleads. `guess`: right without the skill. `slip`: wrong with it.
 * A learner without the skill drops one or two weak choices, so a guess is better than
 * pure chance. A harder question catches more guesses and more slips.
 */
export interface Rates {
  guess: number;
  slip: number;
}
export type QuestionShape = Pick<Question, "kind" | "difficulty">;

const table: Record<Question["kind"], readonly [Rates, Rates, Rates]> = {
  choice: [
    { guess: 0.42, slip: 0.04 },
    { guess: 0.34, slip: 0.08 },
    { guess: 0.3, slip: 0.15 },
  ],
  multi: [
    { guess: 0.14, slip: 0.1 },
    { guess: 0.1, slip: 0.16 },
    { guess: 0.08, slip: 0.24 },
  ],
  number: [
    { guess: 0.08, slip: 0.07 },
    { guess: 0.04, slip: 0.12 },
    { guess: 0.03, slip: 0.18 },
  ],
  order: [
    { guess: 0.2, slip: 0.08 },
    { guess: 0.14, slip: 0.13 },
    { guess: 0.1, slip: 0.2 },
  ],
};
export const ratesOf = (question: QuestionShape): Rates =>
  table[question.kind][question.difficulty - 1] as Rates;

/** "I do not know" is honest: people who know rarely press it. */
const unsureKnown = 0.03;
const unsureUnknown = 0.4;

/** ln P(outcome | knows) - ln P(outcome | does not know). */
export function evidence(question: QuestionShape, outcome: Outcome): number {
  const { guess, slip } = ratesOf(question);
  if (outcome === "unsure") return Math.log(unsureKnown / unsureUnknown);
  if (outcome === "right") return Math.log((1 - slip) / guess);
  return Math.log(slip / (1 - guess));
}
