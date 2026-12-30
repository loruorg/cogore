export const languages = {
  en: { tag: "en", og: "en_US" },
  fr: { tag: "fr", og: "fr_FR" },
  de: { tag: "de", og: "de_DE" },
  zh: { tag: "zh-Hans", og: "zh_CN" },
  ja: { tag: "ja", og: "ja_JP" },
  es: { tag: "es", og: "es_ES" },
  pt: { tag: "pt-BR", og: "pt_BR" },
  ko: { tag: "ko", og: "ko_KR" },
  it: { tag: "it", og: "it_IT" },
  ru: { tag: "ru", og: "ru_RU" },
  tr: { tag: "tr", og: "tr_TR" },
} as const;
export type Locale = keyof typeof languages;
export interface PageImage {
  path: string;
  width: 1200;
  height: 630;
  alt: string;
}
export interface StaticSeo {
  mode?: "static" | "not-found";
  title: string;
  description: string;
  canonicalPath: string;
  indexPolicy: "index" | "noindex";
  locale?: Locale;
  alternates?: Partial<Record<Locale, string>>;
  image?: PageImage;
  structuredData?: Record<string, unknown>[];
  /** The RSS feed of the page group, as a site path. */
  feed?: { title: string; path: string };
}
/** An image that the author gives by URL: its size is not known. */
export interface ArticleImage {
  url: string;
  alt: string;
}
/**
 * A blog post. Its author writes the description and may give an image by URL, so the
 * description length rule and the local image rule do not apply.
 */
export interface ArticleSeo extends Omit<StaticSeo, "mode" | "image"> {
  mode: "article";
  image?: PageImage | ArticleImage;
  article: { published: string; modified: string; author?: string; tags: readonly string[] };
  /** JSON-LD text from the author, already escaped for a script element. Printed as is. */
  authorStructuredData?: string;
}
export interface RequestSeo {
  mode: "request";
  kind: "daily" | "profile" | "share" | "embed";
  title: string;
  description: string;
}
export type SeoProps = StaticSeo | ArticleSeo | RequestSeo;
export const site = "https://cogore.com";
const text = (value: unknown, label: string): string => {
  if (typeof value !== "string" || !value.trim() || value !== value.trim())
    throw new Error(`SEO: a nonempty ${label} is required.`);
  return value;
};
export function pageUrl(value: string): string {
  if (!/^\/(?:[a-zA-Z0-9_-]+(?:\/[a-zA-Z0-9_-]+)*)?$/.test(value))
    throw new Error("SEO: use an absolute page path without a query, fragment or final slash.");
  return site + value;
}
/** The Markdown copy of a page. */
export const markdownUrl = (path: string): string =>
  `${pageUrl(path === "/" ? "/index" : path)}.md`;
/** A search result shows about 60 characters of a title, with the site name. */
const TITLE_LIMIT = 60;
/** The first title that fits a search result with " | Cogore". The last one is the fallback. */
export function fitTitle(...titles: readonly [string, ...string[]]): string {
  const fits = titles.find((title) => [...`${title} | Cogore`].length <= TITLE_LIMIT);
  return fits ?? titles[titles.length - 1] ?? titles[0];
}
export function scriptJson(value: unknown): string {
  const json = JSON.stringify(value);
  if (!json) throw new Error("SEO: structured data must be JSON.");
  return json
    .replaceAll("<", "\\u003c")
    .replaceAll(">", "\\u003e")
    .replaceAll("&", "\\u0026")
    .replaceAll("\u2028", "\\u2028")
    .replaceAll("\u2029", "\\u2029");
}
export function metadata(input: SeoProps) {
  if (
    input.mode !== undefined &&
    input.mode !== "static" &&
    input.mode !== "request" &&
    input.mode !== "not-found" &&
    input.mode !== "article"
  )
    throw new Error("SEO: unsupported metadata mode.");
  const title = text(input.title, "title");
  const description = text(input.description, "description");
  if (input.mode === "request") {
    const prefix = { daily: "DAILY", profile: "PROFILE", share: "SHARE", embed: "SHARE" }[
      input.kind
    ];
    if (
      !prefix ||
      title !== `COGORE_${prefix}_TITLE` ||
      description !== `COGORE_${prefix}_DESCRIPTION`
    )
      throw new Error("SEO: request-time shells need their exact metadata markers.");
    return { request: true as const, title: `${title} | Cogore`, description, lang: "en" };
  }
  if (input.indexPolicy !== "index" && input.indexPolicy !== "noindex")
    throw new Error("SEO: an explicit index policy is required.");
  const locale = input.locale ?? "en";
  const language = languages[locale];
  if (!Object.hasOwn(languages, locale)) throw new Error("SEO: unsupported page locale.");
  const canonical = pageUrl(input.canonicalPath);
  if (
    input.mode === "not-found" &&
    (input.canonicalPath !== "/404" || input.indexPolicy !== "noindex")
  )
    throw new Error("SEO: the not-found mode is limited to the noindex 404 document.");
  const alternates = Object.entries(input.alternates ?? {}).map(([id, route]) => {
    const language = languages[id as Locale];
    if (!Object.hasOwn(languages, id)) throw new Error("SEO: unsupported alternate locale.");
    return { lang: language.tag, og: language.og, url: pageUrl(route) };
  });
  const article = input.mode === "article" ? input : undefined;
  let image: { url: string; alt: string; width?: number; height?: number } | undefined;
  if (input.image && !("path" in input.image)) {
    let url: URL | undefined;
    try {
      url = new URL(input.image.url);
    } catch {
      url = undefined;
    }
    if (!article || (url?.protocol !== "https:" && url?.protocol !== "http:"))
      throw new Error("SEO: an image URL needs the article mode and an absolute http(s) URL.");
    image = { url: url.href, alt: text(input.image.alt, "image alternative") };
  } else if (input.image) {
    if (
      !/^\/og\/[a-z0-9/_-]+\.png$/.test(input.image.path) ||
      input.image.width !== 1200 ||
      input.image.height !== 630
    )
      throw new Error("SEO: a local 1200 by 630 PNG is required.");
    image = {
      ...input.image,
      alt: text(input.image.alt, "image alternative"),
      url: site + input.image.path,
    };
  }
  if (input.indexPolicy === "index") {
    if (!article && ([...description].length < 120 || [...description].length > 155))
      throw new Error("SEO: an indexed description must have 120 to 155 characters.");
    if (!image) throw new Error("SEO: an indexed page needs a preview image.");
    if (
      !alternates.some(
        (alternate) => alternate.lang === language.tag && alternate.url === canonical,
      ) ||
      !input.alternates?.en
    )
      throw new Error("SEO: an indexed page needs its own alternate and an English default.");
    if (!input.structuredData?.length && !article?.authorStructuredData)
      throw new Error("SEO: an indexed page needs structured data.");
  }
  const structured = (input.structuredData ?? []).map((record) => {
    if (
      !record ||
      typeof record["@type"] !== "string" ||
      !record["@type"].trim() ||
      record["@context"] !== "https://schema.org"
    )
      throw new Error("SEO: structured data needs a type and the schema.org context.");
    return scriptJson(record);
  });
  if (article?.authorStructuredData) structured.push(article.authorStructuredData);
  let feed: { title: string; url: string } | undefined;
  if (input.feed) {
    if (!/^\/[a-z0-9/._-]+$/.test(input.feed.path) || input.feed.path.includes(".."))
      throw new Error("SEO: a feed needs a site path.");
    feed = { title: text(input.feed.title, "feed title"), url: site + input.feed.path };
  }
  return {
    request: false as const,
    title: `${title} | Cogore`,
    description,
    lang: language.tag,
    ogLocale: language.og,
    canonical: input.mode === "not-found" ? undefined : canonical,
    robots: `${input.indexPolicy}, follow`,
    // Each page that search engines may list has a Markdown copy (markdown-pages.mjs).
    markdown: input.indexPolicy === "index" ? markdownUrl(input.canonicalPath) : undefined,
    alternates,
    defaultUrl: input.alternates?.en ? pageUrl(input.alternates.en) : undefined,
    image,
    structured,
    type: article ? "article" : "website",
    article: article && {
      published: article.article.published,
      modified: article.article.modified,
      author: article.article.author,
      tags: article.article.tags,
    },
    feed,
  };
}
