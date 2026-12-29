import * as v from "valibot";
import { list, slug, text } from "../text.ts";
import { depths } from "./depths.ts";

/**
 * One lesson: `packages/content/study/lessons/<track>/<id>.yaml`. All text is original
 * English. `text` fields take Markdown (paragraphs, lists, tables, `code`, **bold**) and
 * TeX math in `$...$` or, on its own lines, `$$...$$`.
 */

const CodeSchema = v.strictObject({
  lang: v.picklist(["python", "cpp", "bash", "yaml", "sql", "text"]),
  text: text(3200),
  /** The exact standard output. The code check runs the block and compares. */
  output: v.optional(text(1200)),
  /** Packages besides the standard library. A block with `output` may need only numpy. */
  needs: v.optional(v.array(v.picklist(["numpy", "torch", "jax"]))),
  caption: v.optional(text(140)),
});
export type Code = v.InferOutput<typeof CodeSchema>;

const SectionSchema = v.strictObject({
  title: text(80),
  text: text(4200, 120),
  code: v.optional(CodeSchema),
  /** An interactive lab: `apps/web/src/features/labs/<id>`. */
  lab: v.optional(slug),
});

/** 1 is recall, 2 is use, 3 is a decision with a trade-off. */
const difficulty = v.picklist([1, 2, 3]);
const questionBase = {
  id: slug,
  prompt: text(900),
  /** The reason, shown after the answer. It must also say why the best wrong choice fails. */
  why: text(900, 20),
  difficulty,
};
const positive = v.pipe(v.number(), v.finite(), v.gtValue(0));
const ChoiceSchema = v.strictObject({
  ...questionBase,
  kind: v.literal("choice"),
  figure: v.optional(v.strictObject({ kind: v.picklist(["trace", "curve"]) })),
  choices: list(text(280), 3, 5),
  answer: v.pipe(v.number(), v.integer(), v.minValue(0)),
});
const MultiSchema = v.strictObject({
  ...questionBase,
  kind: v.literal("multi"),
  choices: list(text(280), 4, 6),
  answers: list(v.pipe(v.number(), v.integer(), v.minValue(0)), 1, 5),
});
const NumberSchema = v.strictObject({
  ...questionBase,
  kind: v.literal("number"),
  figure: v.optional(
    v.variant("kind", [
      v.strictObject({ kind: v.literal("share"), step: v.optional(positive) }),
      v.strictObject({ kind: v.literal("blocks"), max: positive, step: positive }),
    ]),
  ),
  answer: v.number(),
  unit: v.optional(text(24)),
  /** Relative tolerance, 0.02 is 2 percent. */
  tolerance: v.pipe(v.number(), v.minValue(0), v.maxValue(0.5)),
  /** Arithmetic that gives the answer: numbers, + - * / ^, parentheses, named functions. */
  check: text(300),
});
const OrderSchema = v.strictObject({
  ...questionBase,
  kind: v.literal("order"),
  /** In the correct order. The page shuffles them. */
  items: list(text(160), 3, 7),
});
export const QuestionSchema = v.variant("kind", [
  ChoiceSchema,
  MultiSchema,
  NumberSchema,
  OrderSchema,
]);
export type Question = v.InferOutput<typeof QuestionSchema>;

/** A review card. A cloze card marks each hidden part of `front` as `{{hidden part}}`. */
export const CardSchema = v.variant("kind", [
  v.strictObject({ id: slug, kind: v.literal("basic"), front: text(400), back: text(700) }),
  v.strictObject({
    id: slug,
    kind: v.literal("cloze"),
    front: text(500),
    note: v.optional(text(400)),
  }),
]);
export type Card = v.InferOutput<typeof CardSchema>;

/** A spoken interview question with the marks of a strong and a weak answer. */
export const AskSchema = v.strictObject({
  id: slug,
  prompt: text(500),
  level: v.picklist(["senior", "staff"]),
  strong: list(text(400), 2, 7),
  weak: list(text(300), 1, 5),
  followUps: list(text(300), 1, 5),
});
export type Ask = v.InferOutput<typeof AskSchema>;

export const LessonSchema = v.strictObject({
  id: slug,
  track: slug,
  title: text(70),
  minutes: v.pipe(v.number(), v.integer(), v.minValue(5), v.maxValue(45)),
  depth: v.picklist(depths),
  /** One sentence for lists and search results. */
  summary: text(170, 40),
  /** Direct prerequisites. The graph must have no cycle. */
  requires: v.pipe(v.array(slug), v.maxLength(5)),
  outcomes: list(text(180), 2, 5),
  sections: list(SectionSchema, 3, 8),
  worked: v.strictObject({
    problem: text(1200),
    steps: list(text(900), 2, 8),
    answer: text(600),
  }),
  exercise: v.strictObject({
    prompt: text(1400),
    hint: text(500),
    solution: text(2600),
    code: v.optional(CodeSchema),
  }),
  questions: list(QuestionSchema, 6, 14),
  cards: list(CardSchema, 5, 14),
  interview: list(AskSchema, 1, 4),
  related: v.optional(
    v.strictObject({
      levels: v.optional(v.array(slug)),
      concepts: v.optional(v.array(slug)),
      code: v.optional(v.array(slug)),
    }),
  ),
});
export type Lesson = v.InferOutput<typeof LessonSchema>;
export type Section = Lesson["sections"][number];
