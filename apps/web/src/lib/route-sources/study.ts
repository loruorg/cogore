import { labs } from "../../features/labs/registry";
import { studyContent } from "../../features/study/content";
import { changedOn } from "../changed-on";
import type { RouteSource } from "../routes-shared";

/**
 * The site lists index pages separately. Tests and old addresses stay out of the sitemap.
 */
export const routes: RouteSource = () => {
  const { lessons, paths, courses } = studyContent();
  const page = (path: string, source: string) => ({
    path,
    locale: "en" as const,
    type: "study" as const,
    indexPolicy: "index" as const,
    ...changedOn(source),
  });
  return [
    ...lessons.map(({ id, track }) =>
      page(`/lessons/${id}`, `packages/content/study/lessons/${track}/${id}.yaml`),
    ),
    ...courses.map(({ id }) => page(`/courses/${id}`, `packages/content/study/courses/${id}.yaml`)),
    ...paths.map(({ id }) => page(`/paths/${id}`, `packages/content/study/paths/${id}.yaml`)),
    ...labs.map(({ id }) => page(`/labs/${id}`, `apps/web/src/features/labs/${id}/`)),
  ];
};
