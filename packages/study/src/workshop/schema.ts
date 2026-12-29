import * as v from "valibot";
import { list, slug, text } from "../text.ts";

/**
 * One coding workshop: `packages/content/study/workshops/<id>/`. `workshop.yaml` holds the
 * text, `starter.py` the file the learner edits (it ends with the checks and runs as
 * `python3 <id>.py`), and `solution.py` the same file, solved.
 */
export const WorkshopSchema = v.strictObject({
  id: slug,
  title: text(70),
  minutes: v.pipe(v.number(), v.integer(), v.minValue(15), v.maxValue(120)),
  level: v.picklist(["warm-up", "interview", "deep"]),
  summary: text(170, 40),
  needs: v.array(v.picklist(["numpy", "torch"])),
  brief: text(2400),
  tasks: list(v.strictObject({ title: text(80), ask: text(700) }), 2, 8),
  hints: list(text(500), 2, 5),
  /** Why the solution works, its cost and the usual mistakes. */
  notes: text(4200, 200),
  extend: list(text(400), 1, 5),
  lessons: list(slug, 1, 8),
});
export type Workshop = v.InferOutput<typeof WorkshopSchema>;
