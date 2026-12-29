import { gradeAnswer, readAnswer } from "../drill/answer.ts";
import { evaluate } from "../lesson/arithmetic.ts";

export const tries = 4;
export type Grade = "bullseye" | "hit" | "twice" | "five" | "ten" | "more";

export function judge(guess: number, answer: number): Grade {
  if (gradeAnswer(guess, { answer, tolerance: 0.05 }) === "right") return "bullseye";
  if (gradeAnswer(guess, { answer, tolerance: 0.2 }) === "right") return "hit";
  const factor = Math.max(guess / answer, answer / guess);
  if (factor <= 2) return "twice";
  if (factor <= 5) return "five";
  if (factor <= 10) return "ten";
  return "more";
}

export function outcome(guesses: readonly number[], answer: number) {
  const last = guesses.at(-1);
  if (last === undefined) return "open";
  const grade = judge(last, answer);
  if (grade === "bullseye" || grade === "hit") return grade;
  return guesses.length >= tries ? "miss" : "open";
}

export const maxLength = 120;
const term = /(?:\d+(?:\.\d+)?|\.\d+)(?:e[+-]?\d+)?(?:\s*(?:[a-zµ]+(?:\/s)?|%))?/giu;

/** Numbers without a unit use the displayed unit. A scale on its own multiplies that number. */
function numberIn(source: string, unit: string) {
  return readAnswer(source, /^[\d.,_ ]+\s*[kMGT]$/u.test(source) ? "" : unit);
}

export function calculate(text: string, unit: string): number | undefined {
  if (text.length > maxLength) return;
  const source = text.trim().replaceAll("×", "*").replaceAll("÷", "/").replaceAll("−", "-");
  // In a formula, 2 * 100 means multiplication, even though the drill parser also accepts 2 x 10^n.
  let value = source.includes("*") ? undefined : numberIn(source, unit);
  if (value === undefined) {
    try {
      const expression = source.replace(term, (token) => {
        const n = numberIn(token, unit);
        if (n === undefined || !Number.isFinite(n)) throw new SyntaxError();
        return String(n);
      });
      value = evaluate(expression);
    } catch {
      return;
    }
  }
  return Number.isFinite(value) && value > 0 ? value : undefined;
}
