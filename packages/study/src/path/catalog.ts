import type { Course, Path } from "./schema.ts";

/** Placement and the prerequisite check need the same order, even before a site build. */
export function lessonIds(item: Path | Course, courses: readonly Course[]) {
  const entries =
    "sequence" in item
      ? item.sequence.flatMap((stage) =>
          "course" in stage ? courses.filter((course) => course.id === stage.course) : [],
        )
      : [item];
  return [
    ...new Set(
      entries.flatMap((course) =>
        course.modules.flatMap((module) =>
          module.steps.flatMap((step) => ("lesson" in step ? [step.lesson] : [])),
        ),
      ),
    ),
  ];
}

export function pathErrors(
  path: Path,
  courses: readonly Course[],
  cases: ReadonlySet<string>,
  workshops: ReadonlySet<string>,
) {
  const errors: string[] = [];
  const entries = new Set<string>();
  const used = new Set<string>();
  if (courses.some(({ id }) => id === path.id)) errors.push("Use distinct course and path IDs.");
  for (const stage of [...path.sequence, path.proof]) {
    const [kind, id] = Object.entries(stage)[0] as [string, string];
    if (entries.has(id)) errors.push(`Repeated stage ${id}.`);
    entries.add(id);
    if ("course" in stage) {
      const course = courses.find((item) => item.id === stage.course);
      if (!course) errors.push(`Unknown course ${id}.`);
      for (const module of course?.modules ?? [])
        for (const step of module.steps) {
          if ("case" in step) used.add(`case:${step.case}`);
          if ("workshop" in step) used.add(`workshop:${step.workshop}`);
        }
    } else if (!(kind === "case" ? cases : workshops).has(id))
      errors.push(`Unknown ${kind} ${id}.`);
  }
  for (const stage of [...path.sequence, path.proof])
    if (!("course" in stage)) {
      const key = "case" in stage ? `case:${stage.case}` : `workshop:${stage.workshop}`;
      if (used.has(key)) errors.push(`Project ${key} is already in a course.`);
    }
  return errors;
}
