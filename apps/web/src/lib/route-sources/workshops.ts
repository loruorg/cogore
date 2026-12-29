import { studyContent } from "../../features/study/content";
import type { RouteSource } from "../routes-shared";

/** The `/workshops` list and one page per item, English content. */
export const routes: RouteSource = () => {
  return ["/workshops", ...studyContent().workshops.map((item) => `/workshops/${item.id}`)].map(
    (path) => ({
      path,
      locale: "en" as const,
      type: "study" as const,
      indexPolicy: "index" as const,
    }),
  );
};
