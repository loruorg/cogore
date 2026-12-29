import * as v from "valibot";
import type { ApiTypes } from "../../lib/api";

/** Code practice session data: the API types, and checks for data that the page keeps. */
export type Session = ApiTypes["CodeSession"];
export type Feedback = ApiTypes["CodeFeedback"];
export type Question = ApiTypes["CodeQuestion"];
export type Level = ApiTypes["CodeLevel"];

export const LEVELS = [
  "junior",
  "mid",
  "senior",
  "staff",
  "principal",
] as const satisfies readonly Level[];

/** The languages a player can pick. Names are product names: they need no translation. */
export const LANGUAGES = [
  ["typescript", "TypeScript"],
  ["javascript", "JavaScript"],
  ["python", "Python"],
  ["java", "Java"],
  ["kotlin", "Kotlin"],
  ["csharp", "C#"],
  ["go", "Go"],
  ["rust", "Rust"],
  ["cpp", "C++"],
  ["swift", "Swift"],
  ["ruby", "Ruby"],
  ["php", "PHP"],
  ["other", null],
] as const satisfies readonly (readonly [string, string | null])[];
export type Language = (typeof LANGUAGES)[number][0];

const text = v.string();

// The id and token go into a shell command, so they must have exactly this form: a UUID
// and 43 base64url characters.
export const CreatedSchema = v.object({
  sessionId: v.pipe(
    v.string(),
    v.regex(/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/iu),
  ),
  uploadToken: v.pipe(v.string(), v.regex(/^[A-Za-z0-9_-]{43}$/u)),
  expiresAt: v.pipe(
    v.string(),
    v.check((value) => !Number.isNaN(Date.parse(value))),
  ),
});
export type CreatedSession = v.InferOutput<typeof CreatedSchema>;

/** Saved feedback and questions are read back from local storage, so they are checked. */
export const QuestionSchema = v.object({ id: text, question: text });
export const FeedbackSchema = v.object({
  verdict: v.picklist(["below", "at", "above"] as const satisfies readonly Feedback["verdict"][]),
  summary: text,
  rubric: v.array(
    v.object({
      id: text,
      score: v.pipe(v.number(), v.integer(), v.minValue(1), v.maxValue(4)),
      note: text,
    }),
  ),
  strengths: v.array(text),
  improvements: v.array(text),
  debrief: v.array(v.object({ id: text, note: text })),
});
