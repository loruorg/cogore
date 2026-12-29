import { type StepKind, stepParts } from "./progress.ts";
import type { Course, Path, Step } from "./schema.ts";

/** What the site knows about the content behind a step. */
export interface StepContent {
  title: string;
  minutes: number;
  /** The page of the step. */
  href: string;
}
export interface ResolvedStep extends StepContent {
  kind: StepKind;
  id: string;
}
export type ResolvedModule = Omit<Course["modules"][number], "steps"> & { steps: ResolvedStep[] };
export type ResolvedCourse = Omit<Course, "modules"> & { modules: ResolvedModule[] };
export type PathStage = ResolvedModule & { kind: "course" | "case" | "workshop"; href: string };
export type ResolvedPath = Omit<Path, "sequence" | "proof"> & { modules: PathStage[] };

/** The step in the form of the path files, for `stepStatus` and `pathProgress`. */
export const stepOf = ({ kind, id }: Pick<ResolvedStep, "kind" | "id">) => ({ [kind]: id }) as Step;

/** Practice that comes after a lesson in a path file belongs to that lesson. A case does not:
 * it teaches on its own. */
const practice: ReadonlySet<StepKind> = new Set(["workshop", "drill"]);
/** A module needs one of these. Drills and workshops alone are not a module. */
const core: ReadonlySet<StepKind> = new Set(["lesson", "level", "case"]);

/** An unavailable lesson takes its practice with it. A case can still stand on its own. */
export function resolveCourses(
  courses: readonly Course[],
  find: (kind: StepKind, id: string) => StepContent | undefined,
): { courses: ResolvedCourse[]; dropped: string[] } {
  const dropped: string[] = [];
  const resolved = courses.map((path) => ({
    ...path,
    modules: path.modules.flatMap((module) => {
      const steps: ResolvedStep[] = [];
      const drop = (kind: StepKind, id: string) =>
        dropped.push(`${path.id}/${module.id}: ${kind} ${id}`);
      let lessonMissing = false;
      for (const step of module.steps) {
        const [kind, id] = stepParts(step);
        const content = find(kind, id);
        if (!practice.has(kind) && kind !== "case") lessonMissing = kind === "lesson" && !content;
        if (content && !(lessonMissing && practice.has(kind))) steps.push({ kind, id, ...content });
        else drop(kind, id);
      }
      if (steps.some(({ kind }) => core.has(kind))) return [{ ...module, steps }];
      for (const { kind, id } of steps) drop(kind, id);
      return [];
    }),
  }));
  return { courses: resolved.filter((path) => path.modules.length > 0), dropped };
}

/** Keep the original progress keys. A shared activity contributes time and credit only once. */
export function resolvePaths(
  source: { paths: readonly Path[]; courses: readonly Course[] },
  find: (kind: StepKind, id: string) => StepContent | undefined,
  proof: (course: Course) => StepContent,
) {
  const { courses, dropped } = resolveCourses(source.courses, find);
  const byId = new Map(courses.map((course) => [course.id, course]));
  for (const course of source.courses) {
    const last = byId.get(course.id)?.modules.at(-1);
    last?.steps.push({ kind: "proof", id: course.id, ...proof(course) });
  }
  const paths = source.paths.map(({ sequence, proof: final, ...path }): ResolvedPath => {
    const seen = new Set<string>();
    const modules = [...sequence, final].map((item): PathStage => {
      if ("course" in item) {
        const course = byId.get(item.course);
        if (!course) throw new Error(`${path.id}: add the missing course ${item.course}.`);
        const steps = course.modules
          .flatMap((module) => module.steps)
          .filter((step) => {
            const key = `${step.kind}:${step.id}`;
            if (seen.has(key)) return false;
            seen.add(key);
            return true;
          });
        return {
          kind: "course",
          id: course.id,
          title: course.title,
          goal: course.summary,
          href: `/courses/${course.id}`,
          steps,
        };
      }
      const [kind, id] =
        "case" in item ? (["case", item.case] as const) : (["workshop", item.workshop] as const);
      const content = find(kind, id);
      if (!content || seen.has(`${kind}:${id}`))
        throw new Error(`${path.id}: give ${kind} ${id} its own place in the path.`);
      seen.add(`${kind}:${id}`);
      return {
        kind,
        id,
        title: content.title,
        goal: "",
        href: content.href,
        steps: [{ kind, id, ...content }],
      };
    });
    return { ...path, modules };
  });
  return { courses, paths, dropped };
}
