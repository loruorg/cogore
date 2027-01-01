import { gradeAnswer, readAnswer } from "../drill/answer.ts";
import type { Question } from "../lesson/schema.ts";

export type BankQuestion =
  | Pick<Extract<Question, { kind: "choice" }>, "kind" | "choices" | "answer" | "figure">
  | { kind: "multi"; choices: string[]; answers: number[] }
  | (Pick<Extract<Question, { kind: "number" }>, "kind" | "answer" | "tolerance" | "figure"> & {
      unit: string;
      calculation?: string;
    })
  | { kind: "order"; items: string[] };
export type QuestionView = BankQuestion & { id: string; prompt: string; why: string };

/** What the learner gave: chosen positions, the order of the items, or typed text. */
export type Given = readonly number[] | string;
/** The part of a question that the page needs to grade it. */
export type Key =
  | { kind: "choice"; answers: readonly number[] }
  | { kind: "number"; answer: number; tolerance: number; unit: string }
  | { kind: "order" | "match"; order: readonly number[] }
  | { kind: "gap"; answer: string }
  | { kind: "recall" };
export type Verdict = "right" | "close" | "wrong" | "unread";

/** `order` holds, for each correct place, the position of its item in the shuffled list. */
export function keyOf(question: Question | QuestionView): Key {
  switch (question.kind) {
    case "choice":
      return { kind: "choice", answers: [question.answer] };
    case "multi":
      return { kind: "choice", answers: question.answers };
    case "number":
      return {
        kind: "number",
        answer: question.answer,
        tolerance: question.tolerance,
        unit: question.unit ?? "",
      };
    case "order": {
      const shuffled = shuffle(question.items.length, question.id);
      return { kind: "order", order: question.items.map((_, index) => shuffled.indexOf(index)) };
    }
  }
}

export function grade(key: Key, given: Given): Verdict {
  if (key.kind === "recall")
    return given === "again" ? "wrong" : given === "good" ? "right" : "unread";
  if (key.kind === "gap") {
    if (typeof given !== "string" || !given.trim()) return "unread";
    const clean = (s: string) =>
      s.trim().normalize("NFKC").replace(/\s+/gu, " ").replaceAll("−", "-");
    const answer = clean(key.answer);
    const typed = clean(given);
    if (/^[+-]?(?:\d+(?:\.\d*)?|\.\d+)$/u.test(answer))
      return readAnswer(typed, "") === Number(answer) ? "right" : "wrong";
    return typed.toLowerCase() === answer.toLowerCase() ? "right" : "wrong";
  }
  if (key.kind === "number") {
    const value = typeof given === "string" ? readAnswer(given, key.unit) : undefined;
    return value === undefined ? "unread" : gradeAnswer(value, key);
  }
  if (typeof given === "string") return "unread";
  if (key.kind !== "choice")
    return key.order.length === given.length &&
      key.order.every((item, place) => given[place] === item)
      ? "right"
      : "wrong";
  const same =
    given.length === key.answers.length && key.answers.every((item) => given.includes(item));
  return same ? "right" : "wrong";
}

/**
 * The same shuffle on each build, so a page does not change without reason. It never gives
 * the correct order.
 */
export function shuffle(count: number, seed: string): number[] {
  if (count < 2) return count ? [0] : [];
  let state = 2166136261;
  for (const letter of seed) state = Math.imul(state ^ letter.charCodeAt(0), 16777619);
  const list = Array.from({ length: count }, (_, index) => index);
  for (let index = count - 1; index > 0; index--) {
    state = Math.imul(state ^ (state >>> 15), 2246822519) + 1;
    const other = (state >>> 0) % (index + 1);
    [list[index], list[other]] = [list[other] as number, list[index] as number];
  }
  return list.every((item, index) => item === index) ? [...list.slice(1), list[0] ?? 0] : list;
}
