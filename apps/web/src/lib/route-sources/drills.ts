import type { RouteSource } from "../routes-shared";

/** Numeric drills: one page, English content. */
export const routes: RouteSource = () => [
  {
    path: "/drills",
    locale: "en" as const,
    type: "study" as const,
    indexPolicy: "index" as const,
  },
];
