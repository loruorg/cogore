import { readLevelMap } from "../map-content";
import type { RouteSource } from "../routes-shared";

/** The read pages of W2: one level page per level (`/l/{id}`) and the numbers page. */
export const routes: RouteSource = () => {
  return [
    ...readLevelMap().map((level) => ({
      path: `/l/${level.id}`,
      locale: "en" as const,
      type: "level" as const,
      indexPolicy: "index" as const,
    })),
    {
      path: "/numbers",
      locale: "en" as const,
      type: "numbers" as const,
      indexPolicy: "index" as const,
    },
  ];
};
