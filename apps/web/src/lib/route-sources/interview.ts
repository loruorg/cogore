import { studyContent } from "../../features/study/content";
import type { RouteSource } from "../routes-shared";

/** The `/interview` list and one page per item, English content. */
export const routes: RouteSource = () => {
  return ["/interview", ...studyContent().cases.map((item) => `/interview/${item.id}`)].map(
    (path) => ({
      path,
      locale: "en" as const,
      type: "study" as const,
      indexPolicy: "index" as const,
    }),
  );
};
