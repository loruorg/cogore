import type { Locale } from "../components/seo/metadata";

/**
 * The route contract. A workstream that publishes indexable pages adds one file to
 * `route-sources/` that exports `routes` (a `RouteSource`). `routes.ts` collects every
 * source, so no workstream edits a shared list.
 */
export interface PublishedRoute {
  path: string;
  locale: Locale;
  type:
    | "site"
    | "level"
    | "challenge"
    | "concept"
    | "comparison"
    | "numbers"
    | "daily"
    | "profile"
    | "blog"
    | "code"
    | "guide"
    | "study";
  indexPolicy: "index" | "noindex";
  /**
   * The day the content changed, never the build day: search engines and IndexNow read it.
   * Omit it when the source has no dated version.
   */
  lastModified?: string;
}

/** Called at build time. Return only pages that this build publishes. */
export type RouteSource = () => readonly PublishedRoute[];
