import { changedOn } from "../changed-on";
import { readLevelMap } from "../map-content";
import type { RouteSource } from "../routes-shared";

/** `cache-02` is in the world folder `cache`. */
const levelFiles = (id: string) => {
  const world = id.slice(0, id.lastIndexOf("-"));
  return [
    `packages/content/levels/${world}/${id}.json`,
    `packages/content/text/en/levels/${world}/${id}.json`,
  ];
};

/** The read pages of W2: one level page per level (`/l/{id}`) and the numbers page. */
export const routes: RouteSource = () => {
  return [
    ...readLevelMap().map((level) => ({
      path: `/l/${level.id}`,
      locale: "en" as const,
      type: "level" as const,
      indexPolicy: "index" as const,
      ...changedOn(...levelFiles(level.id)),
    })),
    {
      path: "/numbers",
      locale: "en" as const,
      type: "numbers" as const,
      indexPolicy: "index" as const,
      ...changedOn("packages/content/prices/", "packages/content/catalog/"),
    },
  ];
};
