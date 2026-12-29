import { labs } from "../../features/labs/registry";
import { studyContent } from "../../features/study/content";
import type { RouteSource } from "../routes-shared";

/**
 * The site lists index pages separately. Tests and old addresses stay out of the sitemap.
 */
export const routes: RouteSource = () => {
  const { lessons, paths, courses } = studyContent();
  const page = (path: string) => ({
    path,
    locale: "en" as const,
    type: "study" as const,
    indexPolicy: "index" as const,
  });
  return [
    ...lessons.map(({ id }) => page(`/lessons/${id}`)),
    ...courses.map(({ id }) => page(`/courses/${id}`)),
    ...paths.map(({ id }) => page(`/paths/${id}`)),
    ...labs.map(({ id }) => page(`/labs/${id}`)),
  ];
};
