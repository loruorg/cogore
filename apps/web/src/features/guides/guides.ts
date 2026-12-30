import { site } from "../../components/seo/metadata";
import { isoDay, plainText } from "../blog/blog";
import type { GuideData } from "./schema";

/** Pure guide helpers. The pages load guides with `astro:content`; these work on plain data. */

export interface Guide {
  slug: string;
  data: GuideData;
  /** The Markdown body without the front matter. */
  body: string;
}

export const GUIDES_PATH = "/guides";
const SLUG = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;

export function guidePath(slug: string): string {
  if (!SLUG.test(slug))
    throw new Error(
      `Guides: the file name "${slug}.md" is not a valid slug. Use lowercase letters, digits and single hyphens.`,
    );
  return `${GUIDES_PATH}/${slug}`;
}

/** Index order; the slug breaks a tie, so the order is stable. */
export function sortGuides<T extends Pick<Guide, "slug" | "data">>(guides: readonly T[]): T[] {
  return [...guides].sort((a, b) => a.data.order - b.data.order || a.slug.localeCompare(b.slug));
}

/** The guides before and after this one in the index order. */
export function neighbours<T extends Pick<Guide, "slug" | "data">>(
  guide: T,
  guides: readonly T[],
): { previous: T | undefined; next: T | undefined } {
  const sorted = sortGuides(guides);
  const index = sorted.findIndex((other) => other.slug === guide.slug);
  return {
    previous: index > 0 ? sorted[index - 1] : undefined,
    next: index >= 0 ? sorted[index + 1] : undefined,
  };
}

/** The guides named in `related`, in that order. A name with no guide stops the build. */
export function relatedGuides<T extends Pick<Guide, "slug" | "data">>(
  guide: T,
  guides: readonly T[],
): T[] {
  return guide.data.related.map((slug) => {
    const found = guides.find((other) => other.slug === slug);
    if (!found || found.slug === guide.slug)
      throw new Error(`Guides: "${guide.slug}" lists "${slug}" as related, which is not a guide.`);
    return found;
  });
}

/** The newest update date of a set of guides, as `YYYY-MM-DD`. */
export function newestUpdate(guides: readonly Pick<Guide, "data">[]): string | undefined {
  return guides
    .map((guide) => isoDay(guide.data.updated))
    .sort()
    .at(-1);
}

/** Guides check their own rules, so a bad file stops the build with a clear message. */
export function checkGuides(guides: readonly Pick<Guide, "slug" | "data">[]): void {
  const seen = { order: new Set<number>(), title: new Set<string>(), meta: new Set<string>() };
  for (const guide of guides) {
    guidePath(guide.slug);
    const { order, metaTitle, description, published, updated } = guide.data;
    if (seen.order.has(order)) throw new Error(`Guides: two guides use order ${order}.`);
    if (seen.title.has(metaTitle)) throw new Error(`Guides: two guides use "${metaTitle}".`);
    if (seen.meta.has(description))
      throw new Error(`Guides: two guides use the same description (${guide.slug}).`);
    if (updated < published)
      throw new Error(`Guides: "${guide.slug}" has an update date before its publish date.`);
    seen.order.add(order);
    seen.title.add(metaTitle);
    seen.meta.add(description);
    relatedGuides(guide, guides);
  }
}

const organization = {
  "@type": "Organization",
  name: "Cogore",
  url: `${site}/`,
  logo: { "@type": "ImageObject", url: `${site}/icons/chip-512.png` },
};

/** The JSON-LD of a guide: one TechArticle and its breadcrumb (Cogore > Guides > guide). */
export function guideStructuredData(input: {
  slug: string;
  data: GuideData;
  indexName: string;
  imageUrl: string | undefined;
}): Record<string, unknown>[] {
  const { slug, data, indexName, imageUrl } = input;
  const url = site + guidePath(slug);
  const title = plainText(data.title);
  return [
    {
      "@context": "https://schema.org",
      "@type": "TechArticle",
      headline: title,
      description: plainText(data.description),
      url,
      mainEntityOfPage: { "@type": "WebPage", "@id": url },
      datePublished: isoDay(data.published),
      dateModified: isoDay(data.updated),
      inLanguage: "en",
      author: organization,
      publisher: organization,
      ...(imageUrl ? { image: imageUrl } : {}),
      isPartOf: { "@type": "CollectionPage", name: indexName, url: site + GUIDES_PATH },
    },
    {
      "@context": "https://schema.org",
      "@type": "BreadcrumbList",
      itemListElement: [
        { "@type": "ListItem", position: 1, name: "Cogore", item: `${site}/` },
        { "@type": "ListItem", position: 2, name: indexName, item: site + GUIDES_PATH },
        { "@type": "ListItem", position: 3, name: title, item: url },
      ],
    },
  ];
}

/** The JSON-LD of the index: a CollectionPage with the list of guides, and its breadcrumb. */
export function indexStructuredData(input: {
  guides: readonly Pick<Guide, "slug" | "data">[];
  name: string;
  description: string;
}): Record<string, unknown>[] {
  const url = site + GUIDES_PATH;
  const guides = sortGuides(input.guides);
  return [
    {
      "@context": "https://schema.org",
      "@type": "CollectionPage",
      name: input.name,
      description: input.description,
      url,
      inLanguage: "en",
      ...(guides.length ? { dateModified: newestUpdate(guides) } : {}),
      mainEntity: {
        "@type": "ItemList",
        numberOfItems: guides.length,
        itemListElement: guides.map((guide, index) => ({
          "@type": "ListItem",
          position: index + 1,
          name: plainText(guide.data.title),
          url: site + guidePath(guide.slug),
        })),
      },
    },
    {
      "@context": "https://schema.org",
      "@type": "BreadcrumbList",
      itemListElement: [
        { "@type": "ListItem", position: 1, name: "Cogore", item: `${site}/` },
        { "@type": "ListItem", position: 2, name: input.name, item: url },
      ],
    },
  ];
}

/** The llms.txt lines of the guides, in index order. */
export function guideLlmsLines(guides: readonly Pick<Guide, "slug" | "data">[]): string[] {
  return sortGuides(guides).map(
    (guide) =>
      `- [${plainText(guide.data.title)}](${site + guidePath(guide.slug)}.md): ${plainText(guide.data.description)}`,
  );
}
