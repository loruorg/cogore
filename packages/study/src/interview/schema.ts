import * as v from "valibot";
import { list, slug, text } from "../text.ts";

export const areas = [
  "pretraining",
  "infrastructure",
  "inference",
  "post-training",
  "environments",
  "evaluation",
  "research",
  "leadership",
] as const;

/** One interview case for a 45 to 60 minute round: `packages/content/study/cases/<id>.yaml`. */
export const CaseSchema = v.strictObject({
  id: slug,
  title: text(70),
  area: v.picklist(areas),
  kind: v.picklist(["design", "debugging", "research", "estimation", "leadership"]),
  minutes: v.pipe(v.number(), v.integer(), v.minValue(20), v.maxValue(75)),
  summary: text(170, 40),
  /** What the interviewer says. */
  prompt: text(1600),
  /** Questions a strong candidate asks, with the interviewer's answer. */
  clarify: list(v.strictObject({ ask: text(240), answer: text(400) }), 3, 10),
  /** Time plan of the round. The minutes add up to `minutes`. */
  plan: list(
    v.strictObject({ phase: text(60), minutes: v.number(), aim: text(240), cue: text(240) }),
    3,
    8,
  ),
  /** The estimates the design rests on. `check` proves each value. */
  numbers: v.pipe(
    v.array(
      v.strictObject({
        label: text(120),
        value: v.number(),
        unit: text(24),
        check: text(300),
        note: v.optional(text(300)),
      }),
    ),
    v.maxLength(12),
  ),
  /** A strong answer, section by section. Same Markdown and math as a lesson. */
  walkthrough: list(
    v.strictObject({ title: text(80), text: text(4200, 120), lab: v.optional(slug) }),
    3,
    9,
  ),
  /** The interviewer changes a condition; the answer says what moves. */
  turns: list(v.strictObject({ ask: text(300), answer: text(900) }), 2, 8),
  rubric: list(
    v.strictObject({
      id: slug,
      criterion: text(120),
      weight: v.pipe(v.number(), v.minValue(0.05), v.maxValue(0.6)),
      weak: text(300),
      senior: text(300),
      staff: text(300),
    }),
    4,
    7,
  ),
  followUp: v.optional(v.strictObject({ ask: text(650), answer: text(750) })),
  pitfalls: list(text(300), 2, 8),
  lessons: list(slug, 2, 12),
});
export type Case = v.InferOutput<typeof CaseSchema>;
