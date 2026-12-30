/** Pure route and cache rules of the service worker (sw.ts). */

/** Runtime caches. Precached files are in the Workbox precache, not here. */
export const RUNTIME_CACHE = Object.freeze({
  /** The shell, the main pages and the paths that the visitor saved. No limit removes them. */
  kept: "cogore-kept-pages",
  /** App pages that are not precached: Path play pages, challenge pages, code
   * practice, review and skip tests. */
  pages: "cogore-pages",
  /** Read pages that the visitor opened. */
  read: "cogore-opened-pages",
  /** Hashed build files that are not precached: ext and labs WASM, other locales. */
  assets: "cogore-assets",
  /** Content pack files that are not precached: other locale packs. */
  content: "cogore-content",
  /** Questions, cards, paths, interview questions and workshop files. */
  study: "cogore-study",
  /** Path packs and shared Path modules. The Path loader writes this cache. */
  path: "cogore-path-v1",
});
/** The read pages of workers that showed the saved copy before the new one. */
export const LEGACY_READ_CACHE = "cogore-read-pages";
/** Older Path caches had one cache for each Path build. */
export const LEGACY_PATH_CACHE = "cogore-private-path-v1-";
/** The page that answers with no connection for a page that is not saved. */
export const OFFLINE_PAGE = "/offline";
/** The pages that the first install saves next to the open page. */
export const SHELL_PAGES: readonly string[] = ["/", OFFLINE_PAGE];
/**
 * The pages of the navigation and the tools, in the order in which a good line fetches them
 * after the install. A page that a build does not have is left out.
 */
export const EARLY_PAGES: readonly string[] = [
  "/run",
  "/train",
  "/estimate",
  "/practice",
  "/paths",
  "/courses",
  "/review",
  "/lessons",
  "/labs",
  "/map",
  "/play/signal-01",
  "/sandbox",
  "/boards",
  "/interview",
  "/drills",
  "/workshops",
  "/settings",
];
/** Data that the early pages read. */
export const STUDY_FILES: readonly string[] = [
  "/study/paths.json",
  "/study/graph.json",
  "/interview/questions.json",
];
/** Large files that a page reads. They are saved when the page is opened, never before. */
const OPENED_FILES: Readonly<Record<string, readonly string[]>> = {
  "/train": ["/packs/train-v1/model.wasm", "/packs/train-v1/lessons.txt"],
};
export const openedFiles = (path: string): readonly string[] => OPENED_FILES[path] ?? [];
/** How many levels a good line fetches ahead of a player. */
export const LEVELS_AHEAD = 10;
export const PAGE_LIMIT = 100;
export const READ_PAGE_LIMIT = 200;

const LOCALE = /^\/(?:en|fr|de|zh|ja|es|pt|ko|it|ru|tr)(?=\/|$)/u;
const SLUG = "[A-Za-z0-9_-]+";
const APP_PAGE = new RegExp(
  `^/(?:play/${SLUG}|challenges|c/${SLUG}|code/${SLUG}/practice|review|paths/${SLUG}/test|courses/${SLUG}/(?:test|proof))$`,
  "u",
);
const READ_PAGE = new RegExp(
  `^/(?:|about|press|privacy|terms|open-source|numbers|learn|map|boards|sandbox|settings|blog|blog/page/[0-9]+|code|guides|integrations|decks|lessons|labs|paths|courses|drills|interview|workshops|run|train|estimate|practice|vs|tools|glossary|(?:tools|learn|l|vs|blog|code|guides|lessons|labs|paths|courses|interview|workshops)/${SLUG})$`,
  "u",
);

/**
 * The cache key of a page. The site is static, so a query never changes the file: a page
 * that keeps its state in the query opens offline with any query.
 */
export const pageKey = (pathname: string): string =>
  pathname
    .replace(/\/+$/u, "")
    .replace(/\.html$/u, "")
    .replace(/^\/index$/u, "") || "/";

/**
 * The runtime cache of a same-origin page, or undefined for a page that is never cached
 * (profiles, shares, rooms, sign-in and other live pages).
 */
export function pageCache(pathname: string): string | undefined {
  const path = pathname.replace(LOCALE, "") || "/";
  if (APP_PAGE.test(path)) return RUNTIME_CACHE.pages;
  if (path === "/" || READ_PAGE.test(path)) return RUNTIME_CACHE.read;
  return undefined;
}
export const isStudyFile = (pathname: string): boolean =>
  /^\/(?:study\/(?:[a-z0-9-]+\/)?[a-z0-9-]+\.json|interview\/questions\.json|workshops\/[a-z0-9-]+\.py)$/u.test(
    pathname,
  );
/** Path packs and modules: the Path loader keeps them, so the worker does not cache them. */
export const isPathFile = (pathname: string): boolean =>
  pathname.startsWith("/packs/path/") || pathname === "/packs/path-builds.json";
export const isBuildAsset = (pathname: string): boolean => pathname.startsWith("/_astro/");
/** A file in a versioned content folder (/packs/<contentVersion>/<file>). */
export const isContentFile = (pathname: string): boolean =>
  /^\/packs\/[A-Za-z0-9][A-Za-z0-9._-]*\/[A-Za-z0-9][A-Za-z0-9._-]*$/u.test(pathname) &&
  !isPathFile(pathname);

/**
 * The entries to remove from a runtime file cache when a new worker activates: files that
 * the current build does not have. `current` lists the build files (pathnames).
 */
export function staleEntries(
  urls: readonly string[],
  current: ReadonlySet<string>,
  origin: string,
): string[] {
  return urls.filter((value) => {
    const url = new URL(value);
    return url.origin !== origin || !current.has(url.pathname);
  });
}
/** Keep the newest `limit` entries. Cache keys are in insertion order. */
export const oldEntries = <T>(keys: readonly T[], limit: number): T[] =>
  keys.slice(0, Math.max(0, keys.length - limit));
