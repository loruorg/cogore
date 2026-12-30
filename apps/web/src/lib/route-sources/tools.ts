import { toolPath, tools } from "../../features/tools/tools";
import { changedOn } from "../changed-on";
import type { RouteSource } from "../routes-shared";

/** The calculators (`/tools/{id}`). The list (`/tools`) is a site page (site-pages.json). */
export const routes: RouteSource = () =>
  tools.map((tool) => ({
    path: toolPath(tool),
    locale: "en" as const,
    type: "site" as const,
    indexPolicy: "index" as const,
    ...changedOn("apps/web/src/features/tools/"),
  }));
