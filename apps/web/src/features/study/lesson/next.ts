import type { ResolvedCourse, ResolvedPath } from "@cogore/study";

/** What follows a lesson on one path, for the end of the lesson page. */
export interface Onward {
  path: string;
  href: string;
  title: string;
  /** The steps after the lesson in the order of the path, `<kind>:<id>` first. */
  steps: { key: string; title: string; href: string }[];
}
/** Enough steps to jump over what a learner already knows. */
const reach = 12;

export function onward(
  paths: readonly (ResolvedPath | ResolvedCourse)[],
  lesson: string,
): Onward[] {
  return paths.flatMap((path) => {
    const steps = path.modules.flatMap((module) => module.steps);
    const at = steps.findIndex((step) => step.kind === "lesson" && step.id === lesson);
    if (at < 0) return [];
    return [
      {
        path: path.id,
        href: `/${"audience" in path ? "courses" : "paths"}/${path.id}`,
        title: path.title,
        steps: steps
          .slice(at + 1, at + 1 + reach)
          .map(({ kind, id, title, href }) => ({ key: `${kind}:${id}`, title, href })),
      },
    ];
  });
}
/** The next step that is left, on the path of the learner or else on the first path. */
export function pickNext(
  options: readonly Onward[],
  current: string | null,
  finished: (key: string) => boolean,
) {
  const option = options.find((item) => item.path === current) ?? options[0];
  const step = option?.steps.find((item) => !finished(item.key));
  return option && step
    ? { ...step, path: option.path, back: option.href, pathTitle: option.title }
    : undefined;
}
