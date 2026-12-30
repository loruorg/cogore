import { readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import previous from "../apps/web/src/features/study/path/previous.json" with { type: "json" };

function attrs(tag) {
  return Object.fromEntries(
    [...tag.matchAll(/([\w:-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)].map((x) => [
      x[1].toLowerCase(),
      x[2] ?? x[3],
    ]),
  );
}
const decode = (value) =>
  value
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&#(x[0-9a-f]+|[0-9]+);/gi, (_, code) => {
      const point =
        code[0].toLowerCase() === "x" ? Number.parseInt(code.slice(1), 16) : Number(code);
      return point <= 0x10ffff ? String.fromCodePoint(point) : "\ufffd";
    })
    .replace(/&amp;/g, "&");
const site = "https://cogore.com";
const languageTags = {
  en: "en",
  fr: "fr",
  de: "de",
  zh: "zh-Hans",
  ja: "ja",
  es: "es",
  pt: "pt-BR",
  ko: "ko",
  it: "it",
  ru: "ru",
  tr: "tr",
};
const ogLocales = {
  en: "en_US",
  fr: "fr_FR",
  de: "de_DE",
  "zh-Hans": "zh_CN",
  ja: "ja_JP",
  es: "es_ES",
  "pt-BR": "pt_BR",
  ko: "ko_KR",
  it: "it_IT",
  ru: "ru_RU",
  tr: "tr_TR",
};
const shells = ["s.html", "embed.html", "daily.html", "u.html"];
const schemaTypes = new Set([
  "Organization",
  "WebSite",
  "VideoGame",
  "LearningResource",
  "DefinedTerm",
  "DefinedTermSet",
  "BreadcrumbList",
  "ProfilePage",
  "ItemList",
  "Course",
  "EducationalOccupationalProgram",
]);
/** The product and each calculator are web applications with questions. */
const toolTypes = new Set(["WebApplication", "FAQPage"]);
const blogTypes = new Set(["Blog", "BlogPosting", "FAQPage"]);
const guideTypes = new Set(["TechArticle", "CollectionPage"]);
// Only a whole "index.html" name is an index page: "learn/geospatial-index.html" is /learn/geospatial-index.
const routeOf = (file) => `/${file.replace(/(?:^|\/)index\.html$|\.html$/, "")}`;
function pageHead(html) {
  const head = html.match(/<head\b[^>]*>([\s\S]*?)<\/head>/i)?.[1] ?? "";
  const records = [...head.matchAll(/<meta\b[^>]*>/gi)].map((x) => attrs(x[0]));
  return {
    head,
    records,
    meta: new Map(records.map((a) => [a.name ?? a.property, decode(a.content ?? "")])),
  };
}
function expectedPolicy(route) {
  if (/^\/(paths|courses)\/[^/]+\/test$/.test(route)) return "noindex";
  if (/^\/courses\/[^/]+\/proof$/.test(route)) return "noindex";
  if (/^\/(paths|courses)(?:\/|$)/.test(route)) return "index";
  // A practice session is a tool page; the lesson is the indexed page.
  if (route === "/practice") return "noindex";
  // The practice wizard is a tool page; the problem page /code/{id} is the indexed page.
  if (/^\/code\/[^/]+\/practice$/.test(route)) return "noindex";
  // The play screen is a tool page; the level page /l/{id} is the indexed page.
  if (
    /^\/(?:play|sandbox|boards|settings|review|recover|signin|ranks|duel|room|embed|offline|404)(?:\/|$)/.test(
      route,
    )
  )
    return "noindex";
  if (
    /^\/(?:map|challenges|c|l|learn|lessons|labs|run|train|estimate|drills|interview|workshops|code|vs|tools|glossary|numbers|about|pricing|open-source|privacy|terms|press)(?:\/|$)/.test(
      route,
    ) ||
    route === "/"
  )
    return "index";
  if (/^\/daily\/[0-9]+$/.test(route)) return "index";
  // The blog index is noindex until a post exists. List pages after the first are noindex.
  if (route === "/blog") return undefined;
  if (/^\/blog\/page\/[0-9]+$/.test(route)) return "noindex";
  if (/^\/blog\/[^/]+$/.test(route)) return "index";
  // The guide index and each guide (English only).
  if (/^\/guides(?:\/[^/]+)?$/.test(route)) return "index";
  if (route === "/integrations" || route === "/decks") return "index";
  // The served public profile and share policy depends on the owner setting.
  if (/^\/(?:u|s)\//.test(route)) return undefined;
  return "unknown";
}
export function checkSeo(pages) {
  const failures = [],
    titles = new Set(),
    descriptions = new Set();
  for (const { file, html } of pages) {
    // Astro emits a static redirect document with no head element.
    const old = /^\/paths\/([^/]+)$/.exec(routeOf(file))?.[1];
    if (old && Object.hasOwn(previous, old)) {
      const course = `/courses/${previous[old]}`;
      if (
        !html.includes(`<meta http-equiv="refresh" content="0;url=${course}">`) ||
        !html.includes('<meta name="robots" content="noindex">') ||
        !html.includes(`<link rel="canonical" href="${site}${course}">`) ||
        !pages.some((page) => routeOf(page.file) === course)
      )
        failures.push(`${file}: Expected a permanent redirect to ${course}.`);
      continue;
    }
    if (shells.includes(file)) {
      const prefix = file === "daily.html" ? "DAILY" : file === "u.html" ? "PROFILE" : "SHARE";
      const markers = [
        `COGORE_${prefix}_TITLE`,
        `COGORE_${prefix}_DESCRIPTION`,
        `<!--COGORE_${prefix}_BODY-->`,
        `COGORE_${prefix}_DATA`,
      ];
      if (!markers.every((marker) => html.includes(marker)))
        failures.push(`${file}: Missing request-time shell marker.`);
      const { head, records } = pageHead(html);
      const titles = [...head.matchAll(/<title\b[^>]*>([^<]*)<\/title>/gi)];
      const descriptions = records.filter((record) => record.name === "description");
      if (
        titles.length !== 1 ||
        titles[0]?.[1] !== `COGORE_${prefix}_TITLE | Cogore` ||
        descriptions.length !== 1 ||
        descriptions[0]?.content !== `COGORE_${prefix}_DESCRIPTION`
      )
        failures.push(`${file}: Expected one exact request-time title and description marker.`);
      if (
        records.some((record) =>
          /^(?:robots$|og:|twitter:)/.test(record.name ?? record.property ?? ""),
        ) ||
        /<link\b[^>]*\brel=["'](?:canonical|alternate)["']/i.test(head) ||
        /<script\b[^>]*\btype=["']application\/ld\+json["']/i.test(head)
      )
        failures.push(`${file}: Request-time shell must not include static live metadata.`);
      for (const marker of markers)
        if (html.split(marker).length !== 2)
          failures.push(`${file}: Expected one request-time marker: ${marker}.`);
      continue;
    }
    const error = (message) => failures.push(`${file}: ${message}`);
    const { head, meta, records } = pageHead(html);
    const titleTags = [...head.matchAll(/<title\b[^>]*>([^<]*)<\/title>/gi)];
    const title = decode(titleTags[0]?.[1] ?? "").trim();
    const lang = attrs(html.match(/<html\b[^>]*>/i)?.[0] ?? "").lang;
    const links = [...head.matchAll(/<link\b[^>]*>/gi)].map((x) => attrs(x[0]));
    const canonicals = links.filter((x) => x.rel === "canonical");
    const canonical = canonicals[0]?.href;
    const description = meta.get("description") ?? "";
    const robots = meta.get("robots");
    const noindex = /\bnoindex\b/i.test(robots ?? "");
    const route = routeOf(file);
    const prefix = route.split("/")[1];
    const locale = Object.hasOwn(languageTags, prefix) ? prefix : "en";
    const localRoute = locale !== "en" ? route.slice(locale.length + 1) || "/" : route;
    const expected = expectedPolicy(localRoute);
    if (!title) error("Missing title.");
    if (titleTags.length !== 1) error("Expected one title.");
    if (!lang) error("Missing page language.");
    else if (lang !== languageTags[locale]) error("Page language does not match its route locale.");
    if (!description) error("Missing description.");
    if (!/^(?:index|noindex),\s*follow$/.test(robots ?? ""))
      error("Missing explicit index policy.");
    if (expected === "unknown") error("Route has no index policy class.");
    else if (expected && (noindex ? "noindex" : "index") !== expected)
      error(`Route requires ${expected}, follow.`);
    const uniqueTags = [
      "description",
      "robots",
      "og:title",
      "og:description",
      "og:url",
      "og:type",
      "og:image",
      "og:image:width",
      "og:image:height",
      "og:image:alt",
      "og:locale",
      "twitter:card",
      "twitter:image",
      "twitter:image:alt",
    ];
    for (const key of uniqueTags) {
      if (records.filter((record) => (record.name ?? record.property) === key).length > 1)
        error(`Duplicate ${key} tag.`);
    }
    if (file === "404.html") {
      if (canonicals.length)
        error("The shared 404 document must not canonicalize missing URLs to another page.");
    } else if (canonicals.length !== 1 || !canonical) error("Expected one canonical URL.");
    else {
      try {
        const url = new URL(decode(canonical));
        if (url.origin !== site || url.search || url.hash || url.username || url.password)
          error("Invalid canonical URL.");
        if (url.pathname !== "/" && url.pathname.endsWith("/"))
          error("Canonical URL has a trailing slash.");
        if (url.pathname !== route) error("A page cannot point its canonical to another page.");
      } catch {
        error("Invalid canonical URL.");
      }
    }
    if (noindex) continue;
    // A blog post is author content: its description, image and JSON-LD follow the post.
    const blogPost = /^\/blog\/[^/]+$/.test(localRoute);
    const blogPage = blogPost || localRoute === "/blog";
    const guidePage = /^\/guides(?:\/[^/]+)?$/.test(localRoute);
    const toolPage = /^\/(?:|pricing|tools\/[^/]+)$/.test(localRoute);
    // A level page links to its play screen.
    const level = localRoute.match(/^\/l\/([a-z0-9]+(?:-[a-z0-9]+)*)$/)?.[1];
    if (level && !new RegExp(`<a\\b[^>]*\\bhref=["']/play/${level}["']`, "i").test(html))
      error("A level page must link to its play screen.");
    // Concept and comparison pages link to Play and to each other.
    const slug = "[a-z0-9]+(?:-[a-z0-9]+)*";
    const learnPage = new RegExp(`^/learn/${slug}$`).test(localRoute);
    const vsPage = new RegExp(`^/vs/${slug}-vs-${slug}$`).test(localRoute);
    const linksTo = (prefix) =>
      new RegExp(`<a\\b[^>]*\\bhref=["']${prefix}${slug}["']`, "i").test(html);
    if ((learnPage || vsPage) && !linksTo("/play/"))
      error("A concept or comparison page must link to a play screen.");
    if (learnPage && !linksTo("/l/")) error("A concept page must link to a level page.");
    if (learnPage && !/"@type"\s*:\s*"DefinedTerm"/.test(head))
      error("A concept page needs DefinedTerm structured data.");
    if (vsPage && !/<table\b/i.test(html)) error("A comparison page needs its aligned table.");
    if (vsPage && !linksTo("/learn/")) error("A comparison page must link to a concept page.");
    if (!blogPost && ([...description].length < 120 || [...description].length > 155))
      error("Description must have 120 to 155 characters.");
    if ([...html.matchAll(/<h1(?:\s|>)/gi)].length !== 1) error("Expected one H1.");
    for (const [label, value, values] of [
      ["title", title, titles],
      ["description", description, descriptions],
    ]) {
      const key = `${lang}:${value}`;
      if (values.has(key)) error(`Duplicate ${label} in this locale.`);
      values.add(key);
    }
    for (const key of [
      "og:title",
      "og:description",
      "og:url",
      "og:type",
      "og:image",
      ...(blogPost ? [] : ["og:image:width", "og:image:height"]),
      "og:image:alt",
      "og:locale",
      "twitter:card",
    ])
      if (!meta.get(key)) error(`Missing ${key}.`);
    if (meta.get("twitter:card") !== "summary_large_image")
      error("Twitter card must use the large image.");
    if (
      meta.get("og:title") !== title ||
      meta.get("og:description") !== description ||
      meta.get("og:url") !== canonical
    )
      error("Open Graph text and URL must match the page metadata.");
    if (blogPost) {
      if (!/^https?:\/\/\S+$/.test(meta.get("og:image") ?? ""))
        error("Open Graph image must use an absolute URL.");
    } else {
      if (meta.get("og:image:width") !== "1200" || meta.get("og:image:height") !== "630")
        error("Open Graph image must be 1200 by 630.");
      if (!/^https:\/\/cogore\.com\/og\/[a-z0-9/_-]+\.png$/.test(meta.get("og:image") ?? ""))
        error("Open Graph image must use a local PNG URL.");
    }
    if (meta.get("og:locale") !== ogLocales[lang])
      error("Open Graph locale does not match the page language.");
    const alternates = links.filter((link) => link.rel === "alternate" && link.hreflang);
    const seenLanguages = new Set();
    for (const alternate of alternates) {
      if (seenLanguages.has(alternate.hreflang)) error("Duplicate language alternate.");
      seenLanguages.add(alternate.hreflang);
      if (
        alternate.hreflang !== "x-default" &&
        !Object.values(languageTags).includes(alternate.hreflang)
      )
        error("Unsupported language alternate.");
      try {
        const url = new URL(decode(alternate.href));
        if (
          url.origin !== site ||
          url.search ||
          url.hash ||
          url.username ||
          url.password ||
          (url.pathname !== "/" && url.pathname.endsWith("/"))
        )
          throw new Error("Invalid URL");
        const target = pages.find((page) => routeOf(page.file) === url.pathname);
        if (!target) error("Language alternate has no built page.");
        else {
          const targetLang = attrs(target.html.match(/<html\b[^>]*>/i)?.[0] ?? "").lang;
          if (alternate.hreflang !== "x-default" && alternate.hreflang !== targetLang)
            error("Language alternate does not match the target language.");
          const targetHead = pageHead(target.html);
          const targetLinks = [...targetHead.head.matchAll(/<link\b[^>]*>/gi)].map((x) =>
            attrs(x[0]),
          );
          if (targetHead.meta.get("robots") !== "index, follow")
            error("Language alternate must be indexable.");
          if (
            !targetLinks.some(
              (link) =>
                link.rel === "alternate" && link.hreflang === lang && link.href === canonical,
            )
          )
            error("Language alternate must link back to this page.");
        }
      } catch {
        error("Invalid language alternate URL.");
      }
    }
    if (!alternates.some((x) => x.hreflang === lang && x.href === canonical))
      error("Missing self language alternate.");
    const english = alternates.find((x) => x.hreflang === "en")?.href;
    if (!english || !alternates.some((x) => x.hreflang === "x-default" && x.href === english))
      error("Missing default language alternate.");
    const schemas = [
      ...head.matchAll(
        /<script\b[^>]*type=["']application\/ld\+json["'][^>]*>([\s\S]*?)<\/script>/gi,
      ),
    ];
    if (!schemas.length) error("Missing structured data.");
    for (const schema of schemas) {
      try {
        const data = JSON.parse(schema[1]);
        // A post may carry the JSON-LD of its author (any schema.org shape).
        if (blogPost) continue;
        if (
          data?.["@context"] !== "https://schema.org" ||
          typeof data["@type"] !== "string" ||
          !data["@type"].trim()
        )
          error("Structured data needs a schema.org context and type.");
        else if (
          !schemaTypes.has(data["@type"]) &&
          !(blogPage && blogTypes.has(data["@type"])) &&
          !(guidePage && guideTypes.has(data["@type"])) &&
          !(toolPage && toolTypes.has(data["@type"])) &&
          !((learnPage || vsPage) && data["@type"] === "FAQPage")
        )
          error("Structured data uses an unsupported page type.");
      } catch {
        error("Invalid structured data JSON.");
      }
    }
  }
  if (!pages.length) failures.push("No built HTML pages found.");
  return failures;
}

export async function checkSeoImages(pages, root) {
  const failures = [];
  for (const { file, html } of pages) {
    if (shells.includes(file)) continue;
    const { meta } = pageHead(html);
    if (meta.get("robots") !== "index, follow") continue;
    const image = meta.get("og:image") ?? "";
    if (!/^https:\/\/cogore\.com\/og\/[a-z0-9/_-]+\.png$/.test(image)) continue;
    try {
      const bytes = await readFile(path.join(root, new URL(image).pathname.slice(1)));
      if (
        bytes.length < 33 ||
        bytes.toString("hex", 0, 8) !== "89504e470d0a1a0a" ||
        bytes.toString("ascii", 12, 16) !== "IHDR" ||
        bytes.readUInt32BE(16) !== 1200 ||
        bytes.readUInt32BE(20) !== 630
      )
        throw new Error("Invalid image");
    } catch {
      failures.push(`${file}: Open Graph image is missing or is not a 1200 by 630 PNG.`);
    }
  }
  return failures;
}

export async function checkCrawlFiles(pages, readAsset) {
  const failures = [];
  async function read(name) {
    try {
      return await readAsset(name);
    } catch {
      failures.push(`${name}: Missing crawl file.`);
      return "";
    }
  }
  const robots = await read("robots.txt");
  if (
    robots &&
    (!/^User-agent:\s*\*\s*$/m.test(robots) ||
      !/^Allow:\s*\/\s*$/m.test(robots) ||
      /^Disallow:\s*\S+/m.test(robots) ||
      !/^Sitemap: https:\/\/cogore\.com\/sitemap\.xml\s*$/m.test(robots))
  )
    failures.push("robots.txt: Allow all crawlers and name the sitemap index.");
  const notFound = pages.find((page) => page.file === "404.html");
  if (!notFound) failures.push("404.html: Missing HTTP error document.");
  else if (pageHead(notFound.html).meta.get("robots") !== "noindex, follow")
    failures.push("404.html: Error document must be noindex, follow.");
  const llms = await read("llms.txt");
  if (llms) {
    if (!llms.includes("system design game") || !llms.includes("License: MIT."))
      failures.push("llms.txt: Missing game description or license.");
    const source = llms.match(/^Source: \[[^\]]+\]\((https:\/\/[^)]+)\)$/m)?.[1];
    if (!source)
      failures.push(
        "llms.txt: A verified repository source link is required; PUBLIC_SOURCE_URL is not set.",
      );
    else {
      try {
        const url = new URL(source);
        if (url.protocol !== "https:" || url.username || url.password || url.search || url.hash)
          throw new Error("Invalid source URL");
      } catch {
        failures.push("llms.txt: Invalid source URL.");
      }
    }
  }
  const index = await read("sitemap.xml");
  const visits = new Map();
  if (index) {
    if (
      !/<sitemapindex\s+xmlns="http:\/\/www\.sitemaps\.org\/schemas\/sitemap\/0\.9">/.test(index) ||
      !index.includes("</sitemapindex>")
    )
      failures.push("sitemap.xml: Invalid sitemap index root.");
    const maps = [...index.matchAll(/<loc>([^<]+)<\/loc>/g)].map((match) => decode(match[1]));
    if (!maps.length) failures.push("sitemap.xml: No locale and type sitemaps.");
    const seen = new Set();
    for (const url of maps) {
      const matched = url.match(
        /^https:\/\/cogore\.com\/(sitemap-(en|fr|de|zh|ja|es|pt|ko|it|ru|tr)-(site|level|challenge|concept|comparison|numbers|code|daily|profile|blog|guide|study)\.xml)$/,
      );
      if (!matched) {
        failures.push("sitemap.xml: Invalid locale and type sitemap URL.");
        continue;
      }
      const [, name, locale] = matched;
      if (seen.has(name)) {
        failures.push(`sitemap.xml: Duplicate sitemap ${name}.`);
        continue;
      }
      seen.add(name);
      const text = await read(name);
      if (!text) continue;
      if (
        !/<urlset\s+xmlns="http:\/\/www\.sitemaps\.org\/schemas\/sitemap\/0\.9">/.test(text) ||
        !text.includes("</urlset>")
      )
        failures.push(`${name}: Invalid sitemap URL set.`);
      const entries = [...text.matchAll(/<url>([\s\S]*?)<\/url>/g)];
      if (!entries.length) failures.push(`${name}: Empty sitemap.`);
      for (const [, entry] of entries) {
        const locations = [...entry.matchAll(/<loc>([^<]+)<\/loc>/g)];
        if (locations.length !== 1) {
          failures.push(`${name}: Expected one URL per entry.`);
          continue;
        }
        const address = decode(locations[0][1]);
        let route;
        try {
          const parsed = new URL(address);
          if (
            parsed.origin !== site ||
            parsed.username ||
            parsed.password ||
            parsed.search ||
            parsed.hash ||
            (parsed.pathname !== "/" && parsed.pathname.endsWith("/"))
          )
            throw new Error("Noncanonical URL");
          route = parsed.pathname;
        } catch {
          failures.push(`${name}: Invalid canonical page URL.`);
          continue;
        }
        const target = pages.find(
          (page) => routeOf(page.file) === route && !shells.includes(page.file),
        );
        const targetHead = target ? pageHead(target.html) : undefined;
        if (!target || targetHead?.meta.get("robots") !== "index, follow")
          failures.push(`${name}: URL is not a built indexable page: ${route}.`);
        else if (
          attrs(target.html.match(/<html\b[^>]*>/i)?.[0] ?? "").lang !== languageTags[locale]
        )
          failures.push(`${name}: Page locale does not match the sitemap: ${route}.`);
        visits.set(route, (visits.get(route) ?? 0) + 1);
        const modified = entry.match(/<lastmod>([^<]+)<\/lastmod>/)?.[1];
        // A page with no dated source has no lastmod. A build date there would be false.
        if (
          modified !== undefined &&
          (!/^\d{4}-\d{2}-\d{2}$/.test(modified) ||
            !Number.isFinite(Date.parse(modified)) ||
            new Date(modified).toISOString().slice(0, 10) !== modified)
        )
          failures.push(`${name}: Invalid lastmod for ${route}.`);
      }
    }
  }
  for (const page of pages) {
    if (shells.includes(page.file) || pageHead(page.html).meta.get("robots") !== "index, follow")
      continue;
    if (visits.get(routeOf(page.file)) !== 1)
      failures.push(`${page.file}: Indexed page must appear in exactly one sitemap.`);
  }
  return failures;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2);
  if (args.some((arg) => !arg.startsWith("--dist="))) throw new Error("Unknown SEO check option.");
  const root = path.resolve(
    args.find((arg) => arg.startsWith("--dist="))?.slice(7) ?? "apps/web/dist",
  );
  const pages = [];
  async function visit(directory) {
    for (const entry of await readdir(directory, { withFileTypes: true })) {
      const file = path.join(directory, entry.name);
      if (entry.isDirectory()) await visit(file);
      else if (entry.name.endsWith(".html"))
        pages.push({
          file: path.relative(root, file).replaceAll(path.sep, "/"),
          html: await readFile(file, "utf8"),
        });
    }
  }
  await visit(root);
  let failures = [
    ...checkSeo(pages),
    ...(await checkSeoImages(pages, root)),
    ...(await checkCrawlFiles(pages, (name) => readFile(path.join(root, name), "utf8"))),
  ];
  // The source link is a release value. CI sets it; a local build can omit it.
  if (!process.env.CI && !process.env.PUBLIC_SOURCE_URL) {
    const local = failures.filter((failure) => failure.includes("PUBLIC_SOURCE_URL is not set"));
    if (local.length) console.warn(`${local.join("\n")} CI requires it.`);
    failures = failures.filter((failure) => !local.includes(failure));
  }
  if (failures.length) {
    console.error(failures.join("\n"));
    process.exitCode = 1;
  } else
    console.log(
      `Head contract checks passed on ${pages.filter((page) => !shells.includes(page.file)).length} static pages; ${pages.filter((page) => shells.includes(page.file)).length} request-time shells have their required markers. Served API metadata needs separate tests.`,
    );
}
