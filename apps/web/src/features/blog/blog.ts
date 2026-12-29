import { site } from "../../components/seo/metadata";
import type { PostData } from "./schema";

/** Pure blog helpers. The pages load posts with `astro:content`; these work on plain data. */

export interface Post {
  slug: string;
  data: PostData;
  /** The Markdown body without the front matter. */
  body: string;
}

export const BLOG_PATH = "/blog";
export const PAGE_SIZE = 20;
const SLUG = /^[A-Za-z0-9][A-Za-z0-9_-]*$/;

export function postPath(slug: string): string {
  if (!SLUG.test(slug))
    throw new Error(
      `Blog: the file name "${slug}.md" is not a valid slug. Use letters, digits, hyphens and underscores.`,
    );
  return `${BLOG_PATH}/${slug}`;
}

/** Page 1 is `/blog`; page 2 and later are `/blog/page/{n}`. */
export const listPath = (page: number): string =>
  page <= 1 ? BLOG_PATH : `${BLOG_PATH}/page/${page}`;

/** `YYYY-MM-DD` in UTC. */
export const isoDay = (date: Date): string => date.toISOString().slice(0, 10);

const dayFormat = new Intl.DateTimeFormat("en-US", { dateStyle: "medium", timeZone: "UTC" });
export const displayDay = (date: Date): string => dayFormat.format(date);

/** The latest date of a post: the update date when it is later than the publish date. */
export function modifiedDate(data: PostData): Date {
  const updated = data.updatedDate;
  return updated && updated > data.publishDate ? updated : data.publishDate;
}

/** The site copy rule has no em dash. A dash between words becomes a spaced hyphen. */
export const plainText = (text: string): string => text.replace(/\s*\u2014\s*/g, " - ");

/** Newest first; the slug breaks a tie, so the order is stable. */
export function sortPosts<T extends Pick<Post, "slug" | "data">>(posts: readonly T[]): T[] {
  return [...posts].sort(
    (a, b) =>
      b.data.publishDate.getTime() - a.data.publishDate.getTime() || a.slug.localeCompare(b.slug),
  );
}

export function pageCount(total: number): number {
  return Math.max(1, Math.ceil(total / PAGE_SIZE));
}

export function pageOf<T>(posts: readonly T[], page: number): T[] {
  return posts.slice((page - 1) * PAGE_SIZE, page * PAGE_SIZE);
}

/** About 230 words a minute; code and markup count as words. At least one minute. */
export function readingMinutes(markdown: string): number {
  const words = markdown
    .replace(/<[^>]+>/g, " ")
    .replace(/\]\([^)]*\)/g, "]")
    .match(/[\p{L}\p{N}][\p{L}\p{N}'’.-]*/gu);
  return Math.max(1, Math.round((words?.length ?? 0) / 230));
}

/** Up to `count` other posts: the most shared tags first, then the newest. */
export function relatedPosts<T extends Pick<Post, "slug" | "data">>(
  post: T,
  posts: readonly T[],
  count = 3,
): T[] {
  const tags = new Set(post.data.tags.map((tag) => tag.toLowerCase()));
  const shared = (other: T) => other.data.tags.filter((tag) => tags.has(tag.toLowerCase())).length;
  return sortPosts(posts.filter((other) => other.slug !== post.slug))
    .map((other, order) => ({ other, order, score: shared(other) }))
    .sort((a, b) => b.score - a.score || a.order - b.order)
    .slice(0, count)
    .map(({ other }) => other);
}

export interface PostImage {
  /** The `src` of the page image: a site path or an absolute URL. */
  src: string;
  /** The absolute URL for Open Graph and JSON-LD. */
  url: string;
  alt: string;
}

/** The post image from `image` (an https URL or a site path) and `image_alt`. */
export function postImage(data: PostData): PostImage | undefined {
  const value = data.image;
  if (!value) return undefined;
  const alt = plainText(data.image_alt ?? data.title);
  if (value.startsWith("/") && !value.startsWith("//"))
    return { src: value, url: site + value, alt };
  try {
    const url = new URL(value);
    if (url.protocol === "https:" || url.protocol === "http:")
      return { src: url.href, url: url.href, alt };
  } catch {
    // Not a URL: the post shows no image.
  }
  console.warn(`Blog: the image "${value}" is not an https URL or a site path. It is not shown.`);
  return undefined;
}

/**
 * The author's JSON-LD, printed as written. Invalid JSON is dropped (with a build warning),
 * and the page then gets the generated records. A `</` inside a JSON string becomes `<\/`,
 * so the text cannot close its script element.
 */
export function authorSchema(text: string | undefined, slug: string): string | undefined {
  if (!text) return undefined;
  try {
    JSON.parse(text);
  } catch {
    console.warn(`Blog: schema_json of "${slug}" is not valid JSON. The page uses its own.`);
    return undefined;
  }
  return text.replaceAll("</", "<\\/");
}

const organization = {
  "@type": "Organization",
  name: "Cogore",
  url: `${site}/`,
  logo: { "@type": "ImageObject", url: `${site}/icons/chip-512.png` },
};

/** The JSON-LD records of a post page. */
export function postStructuredData(input: {
  slug: string;
  data: PostData;
  image: PostImage | undefined;
  blogName: string;
  /** The author's JSON-LD: when set, the page prints it and adds only the breadcrumb. */
  authorJson: string | undefined;
}): Record<string, unknown>[] {
  const { slug, data, image, blogName, authorJson } = input;
  const url = site + postPath(slug);
  const breadcrumb = {
    "@context": "https://schema.org",
    "@type": "BreadcrumbList",
    itemListElement: [
      { "@type": "ListItem", position: 1, name: "Cogore", item: `${site}/` },
      { "@type": "ListItem", position: 2, name: blogName, item: site + BLOG_PATH },
      { "@type": "ListItem", position: 3, name: plainText(data.title), item: url },
    ],
  };
  if (authorJson) return authorJson.includes('"BreadcrumbList"') ? [] : [breadcrumb];
  const records: Record<string, unknown>[] = [
    {
      "@context": "https://schema.org",
      "@type": "BlogPosting",
      headline: plainText(data.title),
      description: plainText(data.description),
      url,
      mainEntityOfPage: { "@type": "WebPage", "@id": url },
      datePublished: isoDay(data.publishDate),
      dateModified: isoDay(modifiedDate(data)),
      inLanguage: "en",
      author: data.author ? { "@type": "Person", name: data.author } : organization,
      publisher: organization,
      ...(image ? { image: image.url } : {}),
      ...(data.tags.length ? { keywords: data.tags.join(", ") } : {}),
      isPartOf: { "@type": "Blog", name: blogName, url: site + BLOG_PATH },
    },
  ];
  if (data.faq.length)
    records.push({
      "@context": "https://schema.org",
      "@type": "FAQPage",
      mainEntity: data.faq.map((item) => ({
        "@type": "Question",
        name: plainText(item.question),
        acceptedAnswer: { "@type": "Answer", text: plainText(item.answer) },
      })),
    });
  records.push(breadcrumb);
  return records;
}

/** Paragraphs of an FAQ answer: blank lines split them. */
export const paragraphs = (text: string): string[] =>
  plainText(text)
    .split(/\n\s*\n/)
    .map((part) => part.trim())
    .filter(Boolean);

const xml = (value: string) =>
  value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&apos;");

/** RSS 2.0 of the posts, newest first. The feed holds titles and descriptions. */
export function rssDocument(
  posts: readonly Pick<Post, "slug" | "data">[],
  channel: { title: string; description: string },
): string {
  const sorted = sortPosts(posts);
  const latest = Math.max(...sorted.map((post) => modifiedDate(post.data).getTime()));
  const items = sorted.map((post) => {
    const link = site + postPath(post.slug);
    return [
      "    <item>",
      `      <title>${xml(plainText(post.data.title))}</title>`,
      `      <link>${link}</link>`,
      `      <guid isPermaLink="true">${link}</guid>`,
      `      <pubDate>${post.data.publishDate.toUTCString()}</pubDate>`,
      `      <description>${xml(plainText(post.data.description))}</description>`,
      ...post.data.tags.map((tag) => `      <category>${xml(tag)}</category>`),
      "    </item>",
    ].join("\n");
  });
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom">',
    "  <channel>",
    `    <title>${xml(channel.title)}</title>`,
    `    <link>${site}${BLOG_PATH}</link>`,
    `    <description>${xml(channel.description)}</description>`,
    "    <language>en</language>",
    `    <atom:link href="${site}${BLOG_PATH}/rss.xml" rel="self" type="application/rss+xml" />`,
    ...(sorted.length
      ? [`    <lastBuildDate>${new Date(latest).toUTCString()}</lastBuildDate>`]
      : []),
    ...items,
    "  </channel>",
    "</rss>",
    "",
  ].join("\n");
}
