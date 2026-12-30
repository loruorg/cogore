import { studyContent } from "../../features/study/content";
import { changedOn } from "../changed-on";
import type { RouteSource } from "../routes-shared";

/** The `/interview` list and one page per item, English content. */
export const routes: RouteSource = () => {
  const page = (path: string, source: string) => ({
    path,
    locale: "en" as const,
    type: "study" as const,
    indexPolicy: "index" as const,
    ...changedOn(source),
  });
  const folder = "packages/content/study/cases/";
  return [
    page("/interview", folder),
    ...studyContent().cases.map(({ id }) => page(`/interview/${id}`, `${folder}${id}.yaml`)),
  ];
};
