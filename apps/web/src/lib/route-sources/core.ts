import { privacyUpdated, termsUpdated } from "../../components/legal/contact";
import { publishedChallengeRoutes } from "../challenge-seo-build";
import { readLevelMap } from "../map-content";
import type { RouteSource } from "../routes-shared";
import pages from "../site-pages.json";

/** The site pages with a dated text. The others have no `lastmod`. */
const dated: Record<string, string> = { "/privacy": privacyUpdated, "/terms": termsUpdated };

// Add a route only when its page and approved language content are published.
export const routes: RouteSource = () => {
  return [
    ...Object.values(pages).map((page) => ({
      path: page.path,
      locale: "en" as const,
      type: "site" as const,
      indexPolicy: "index" as const,
      ...(dated[page.path] ? { lastModified: dated[page.path] } : {}),
    })),
    // The play screen is a tool page: noindex, follow. Search traffic lands
    // on the level page `/l/{id}` (route-sources/levels.ts), which links to Play.
    ...readLevelMap().map((level) => ({
      path: `/play/${level.id}`,
      locale: "en" as const,
      type: "level" as const,
      indexPolicy: "noindex" as const,
    })),
    ...(import.meta.env.PUBLIC_CHALLENGES === "on" ? publishedChallengeRoutes() : []),
  ];
};
