import { studyContent } from "../../features/study/content";
import { changedOn } from "../changed-on";
import type { RouteSource } from "../routes-shared";

/** The `/workshops` list and one page per item, English content. */
export const routes: RouteSource = () => {
  const page = (path: string, source: string) => ({
    path,
    locale: "en" as const,
    type: "study" as const,
    indexPolicy: "index" as const,
    ...changedOn(source),
  });
  const folder = "packages/content/study/workshops/";
  return [
    page("/workshops", folder),
    ...studyContent().workshops.map(({ id }) => page(`/workshops/${id}`, `${folder}${id}/`)),
  ];
};
