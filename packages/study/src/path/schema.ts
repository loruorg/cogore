import * as v from "valibot";
import { list, slug, text } from "../text.ts";

export const TracksSchema = v.array(v.strictObject({ id: slug, title: text(48), aim: text(160) }));
export type Track = v.InferOutput<typeof TracksSchema>[number];

const Project = v.union([v.strictObject({ workshop: slug }), v.strictObject({ case: slug })]);
const StepSchema = v.union([
  v.strictObject({ lesson: slug }),
  v.strictObject({ level: slug }),
  v.strictObject({ code: slug }),
  Project,
  v.strictObject({ drill: slug }),
]);
/** The resolver adds one mixed test per course. Authors cannot place it before the end. */
export type Step = v.InferOutput<typeof StepSchema> | { proof: string };

const description = {
  id: slug,
  title: text(60),
  order: v.pipe(v.number(), v.integer(), v.minValue(1)),
  summary: text(200, 40),
  goal: text(300, 40),
};

export const CourseSchema = v.strictObject({
  ...description,
  audience: text(200),
  modules: list(
    v.strictObject({
      id: slug,
      title: text(60),
      goal: text(200, 20),
      steps: list(StepSchema, 2, 24),
    }),
    2,
    20,
  ),
});
export type Course = v.InferOutput<typeof CourseSchema>;

export const PathSchema = v.strictObject({
  ...description,
  from: text(60),
  to: text(60),
  sequence: v.pipe(
    list(v.union([v.strictObject({ course: slug }), Project]), 2, 30),
    v.check(
      (items) => items.filter((item) => "course" in item).length >= 2,
      "Include at least two courses.",
    ),
  ),
  proof: Project,
});
export type Path = v.InferOutput<typeof PathSchema>;
