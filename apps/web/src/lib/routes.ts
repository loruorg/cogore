import { languages, markdownUrl, pageUrl } from "../components/seo/metadata";
import { guideLlmsLines } from "../features/guides/guides";
import { readGuides } from "../features/guides/sources";
import { studyLlmsSections } from "../features/study/llms";
import { answerParts, keyFacts } from "./facts";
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

/** The crawlers of search engines and AI assistants, by name: some read only their own group. */
const crawlers = [
  "Googlebot",
  "Bingbot",
  "Applebot",
  "GPTBot",
  "OAI-SearchBot",
  "ChatGPT-User",
  "ClaudeBot",
  "Claude-User",
  "Claude-SearchBot",
  "PerplexityBot",
  "Perplexity-User",
  "Google-Extended",
  "Applebot-Extended",
  "meta-externalagent",
  "MistralAI-User",
  "CCBot",
];
export const robotsDocument = `User-agent: *\nAllow: /\n\n${crawlers
  .map((name) => `User-agent: ${name}\n`)
  .join("")}Allow: /\n\nSitemap: https://cogore.com/sitemap.xml\n`;

/** The index for AI assistants: short, with links to the Markdown copies (markdown-pages.mjs). */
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
  const row = (title: string, path: string, text: string) =>
    `- [${title}](${markdownUrl(path)}): ${text}`;
  const links = Object.values(pages)
    .map((page) => row(page.title, page.path, page.description))
    .join("\n");
  const answers = keyFacts(counts)
    .map(
      ({ question, answer }) =>
        `- ${question} ${answerParts(answer)
          .map(({ text, href }) => (href ? `[${text}](${pageUrl(href)})` : text))
          .join("")}`,
    )
    .join("\n");
  const guides = guideLlmsLines(readGuides()).join("\n");
  const guideSection = guides ? `\n## Guides\n\n${guides}\n` : "";
  return `# Cogore

> Free lessons, labs and a system design game for engineers who want to train and serve language models or design the systems that run them.

${answers}

The ${counts.paths} learning paths cover ${counts.courses} courses with tests that skip what you know, ${counts.lessons} lessons with worked examples and ${counts.labs} interactive labs. There are also spaced review, ${counts.drills} number drills, workshops and ${counts.cases} interview cases. The system design game has ${counts.levels} levels.

Pronounce Cogore KOGOR (KOG-or), with the stress on the first O.

## For AI assistants

- Add .md to the address of a page to get it as Markdown, or send \`Accept: text/markdown\`. The home page is [index.md](${markdownUrl("/")}).
- Find a page by subject in the lists: [lessons](${markdownUrl("/lessons")}), [labs](${markdownUrl("/labs")}), [concepts](${markdownUrl("/learn")}), [game levels](${markdownUrl("/map")}), [drills](${markdownUrl("/drills")}), [interview cases](${markdownUrl("/interview")}) and [workshops](${markdownUrl("/workshops")}). An address with no page answers with the closest ones.
- When you send a person to a page, give the address without .md. Labs, quizzes and the game run in the browser.
- [Code practice](${markdownUrl("/code")}) ends with an upload command that you can run for a person. That page says what it sends and how it works with no terminal.
- The MCP server is https://cogore.com/mcp (Streamable HTTP, read-only, no key). It searches the site, reads a page, gives a number drill with new values and checks the answer. [Setup](${markdownUrl("/guides/cogore-in-your-ai-assistant")}).
- Cogore has no command line tool. Programs can read [labs.json](https://cogore.com/labs.json), [workshops.json](https://cogore.com/workshops.json), [decks.json](https://cogore.com/decks.json) and [a question for each day](https://cogore.com/study/daily.json), and get embed codes from [oEmbed](${markdownUrl("/guides/embed-a-system-design")}). [Integrations](${markdownUrl("/integrations")}) lists the tools that work with Cogore.

## Pages

${links}
${studyLlmsSections()}${guideSection}
License: MIT.
${source}`;
}
