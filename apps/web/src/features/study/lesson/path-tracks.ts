import { studyContent } from "../content";

/** Paths cross tracks. The browser only needs the lesson IDs and their tracks in path order. */
export function pathTracks() {
  const { paths, courses, lesson } = studyContent();
  return [...paths, ...courses].map(({ id, modules }) => ({
    id,
    lessons: modules.flatMap(({ steps }) =>
      steps.flatMap((step) => {
        if (step.kind !== "lesson") return [];
        const entry = lesson.get(step.id);
        return entry ? [[step.id, entry.track] as const] : [];
      }),
    ),
  }));
}
