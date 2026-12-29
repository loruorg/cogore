import { languages, pageUrl } from "../components/seo/metadata";
import { guideLlmsLines } from "../features/guides/guides";
import { readGuides } from "../features/guides/sources";
import { studyLlmsSections } from "../features/study/llms";
import type { PublishedRoute, RouteSource } from "./routes-shared";
import type { SiteCounts } from "./site-counts";
import pages from "./site-pages.json";

export type { PublishedRoute, RouteSource } from "./routes-shared";

/**
 * Every file in `route-sources/` exports `routes`. Sources are sorted by file name, so
 * the order is stable. Test files and files that start with `_` are not sources.
 */
const sources = import.meta.glob<{ routes: RouteSource }>(
  ["./route-sources/*.ts", "!./route-sources/*.test.ts", "!./route-sources/_*.ts"],
  { eager: true },
);

export const routeSources = (): readonly [string, RouteSource][] =>
  Object.entries(sources)
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([file, module]) => {
      if (typeof module.routes !== "function")
        throw new Error(`A route source must export a routes function: ${file}`);
      return [file, module.routes];
    });

export const publishedRoutes = (): readonly PublishedRoute[] =>
  routeSources().flatMap(([, routes]) => routes());

let siteLocales: readonly PublishedRoute["locale"][] | undefined;
/** Locales whose site pages this build publishes. The footer lists them. */
export function publishedLocales(): readonly PublishedRoute["locale"][] {
  siteLocales ??= [
    ...new Set(
      publishedRoutes()
        .filter((route) => route.type === "site")
        .map((route) => route.locale),
    ),
  ];
  return siteLocales;
}

const xml = (value: string) =>
  value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&apos;");
export function sitemapGroups(routes: readonly PublishedRoute[] = publishedRoutes()) {
  const groups = new Map<string, PublishedRoute[]>();
  const paths = new Set<string>();
  for (const route of routes) {
    pageUrl(route.path);
    if (
      !Object.hasOwn(languages, route.locale) ||
      ![
        "site",
        "level",
        "challenge",
        "concept",
        "comparison",
        "numbers",
        "daily",
        "profile",
        "blog",
        "code",
        "guide",
        "study",
      ].includes(route.type) ||
      !["index", "noindex"].includes(route.indexPolicy)
    )
      throw new Error(`Invalid published route class: ${route.path}`);
    if (
      route.locale !== "en" &&
      route.path !== `/${route.locale}` &&
      !route.path.startsWith(`/${route.locale}/`)
    )
      throw new Error(`The route locale does not match its path: ${route.path}`);
    if (paths.has(route.path)) throw new Error(`Duplicate published route: ${route.path}`);
    paths.add(route.path);
    if (
      route.lastModified &&
      (!/^\d{4}-\d{2}-\d{2}$/.test(route.lastModified) ||
        new Date(route.lastModified).toISOString().slice(0, 10) !== route.lastModified)
    )
      throw new Error(`Invalid content-version date: ${route.path}`);
    if (route.indexPolicy === "noindex") continue;
    const key = `${route.locale}-${route.type}`;
    groups.set(key, [...(groups.get(key) ?? []), route]);
  }
  return [...groups]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([key, entries]) => ({
      key,
      path: `/sitemap-${key}.xml`,
      routes: entries.sort((a, b) => a.path.localeCompare(b.path)),
    }));
}

export function sitemapIndex() {
  return `<?xml version="1.0" encoding="UTF-8"?>\n<sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${sitemapGroups()
    .map((group) => `  <sitemap><loc>https://cogore.com${xml(group.path)}</loc></sitemap>`)
    .join("\n")}\n</sitemapindex>\n`;
}

export function sitemapDocument(routes: readonly PublishedRoute[]) {
  // Validate this exact set, even when called outside the Astro route builder.
  const entries = sitemapGroups(routes).flatMap((group) => group.routes);
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${entries.map((route) => `  <url><loc>${xml(pageUrl(route.path))}</loc>${route.lastModified ? `<lastmod>${route.lastModified}</lastmod>` : ""}</url>`).join("\n")}\n</urlset>\n`;
}

export const robotsDocument =
  "User-agent: *\nAllow: /\n\nSitemap: https://cogore.com/sitemap.xml\n";

export function llmsDocument(counts: SiteCounts, sourceUrl?: string) {
  let source = "";
  if (sourceUrl) {
    const url = new URL(sourceUrl);
    if (url.protocol !== "https:" || url.username || url.password || url.search || url.hash)
      throw new Error(
        "The source link must be an HTTPS repository URL without credentials or a query.",
      );
    source = `\nSource: [Repository](${url.href.replaceAll("(", "%28").replaceAll(")", "%29")})\n`;
  }
  const links = Object.values(pages)
    .map((page) => `- [${page.title}](${pageUrl(page.path)}): ${page.description}`)
    .join("\n");
  const guides = guideLlmsLines(readGuides()).join("\n");
  const guideSection = guides ? `\n## Guides\n\n${guides}\n` : "";
  return `# Cogore\n\nCogore teaches you how to train and serve language models, starting with pretraining. Each path lists the skills you can practice, such as planning a training run and using numbers to explain your choices. You can study for free without an account.\n\nThe ${counts.paths} learning paths cover ${counts.courses} courses with skip tests, ${counts.lessons} lessons with worked examples and ${counts.labs} interactive labs. You can also practice with spaced review, ${counts.drills} number drills, workshops and ${counts.cases} interview cases.\n\nIn the system design game, players connect infrastructure parts and test their designs in a deterministic simulation across ${counts.levels} levels.\n\nPronounce Cogore KOGOR (KOG-or), with the stress on the first O.\n\n## Pages\n\n${links}\n${studyLlmsSections()}${guideSection}\nLicense: MIT.\n${source}`;
}
