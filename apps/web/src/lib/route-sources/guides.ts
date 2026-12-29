import { isoDay } from "../../features/blog/blog";
import { GUIDES_PATH, guidePath, newestUpdate } from "../../features/guides/guides";
import { readGuides } from "../../features/guides/sources";
import type { RouteSource } from "../routes-shared";

/**
 * The guides (`/guides`, `/guides/{slug}`). Guides are English only. Each page carries the
 * update date of its guide; the index carries the newest one.
 */
export const routes: RouteSource = () => {
  const guides = readGuides();
  if (!guides.length) return [];
  const newest = newestUpdate(guides);
  return [
    {
      path: GUIDES_PATH,
      locale: "en" as const,
      type: "guide" as const,
      indexPolicy: "index" as const,
      ...(newest ? { lastModified: newest } : {}),
    },
    ...guides.map((guide) => ({
      path: guidePath(guide.slug),
      locale: "en" as const,
      type: "guide" as const,
      indexPolicy: "index" as const,
      lastModified: isoDay(guide.data.updated),
    })),
  ];
};
