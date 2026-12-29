import type { Case } from "@cogore/study/interview";

export type Clips = Record<string, string>;
export type DayCase = Pick<Case, "id" | "title" | "minutes" | "kind">;
export interface Link {
  title: string;
  href: string;
}
/** One case as the page gives it to the live round. Fields named `html` are built from checked content. */
export interface CaseData {
  id: string;
  kind: Case["kind"];
  clips: Clips;
  example: string;
  day: DayCase[];
  minutes: number;
  prompt: string;
  clarify: { ask: string; answer: string }[];
  plan: Case["plan"];
  numbers: { label: string; note: string; value: number; unit: string; calculation: string }[];
  turns: { ask: string; answer: string }[];
  rubric: Case["rubric"];
  /** Lessons that repair each rubric row, by row ID. */
  fixes: Record<string, Link[]>;
}
/** One spoken question of a lesson, in `/interview/questions.json`. */
export interface Spoken {
  id: string;
  lesson: string;
  clips: Clips;
  title: string;
  track: string;
  level: "senior" | "staff";
  prompt: string;
  strong: string[];
  weak: string[];
  followUps: string[];
}
