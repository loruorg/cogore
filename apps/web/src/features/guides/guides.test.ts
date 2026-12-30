import { describe, expect, it } from "vitest";
import { routes } from "../../lib/route-sources/guides";
import {
  checkGuides,
  type Guide,
  guideLlmsLines,
  guidePath,
  guideStructuredData,
  indexStructuredData,
  neighbours,
  relatedGuides,
  sortGuides,
} from "./guides";
import { parseGuide, readGuides } from "./sources";

const front = (title: string, order: number, related: string[]) =>
  [
    `title: "How to ${title}"`,
    `metaTitle: "${title}"`,
    `description: "${`About ${title}. `.padEnd(130, "x")}"`,
    `order: ${order}`,
    "published: 2026-10-30",
    "updated: 2026-10-30",
    `related: [${related.join(", ")}]`,
    "cta:",
    '  text: "Try it."',
    '  label: "Open the sandbox"',
    "  href: /sandbox",
  ].join("\n");
const guide = (slug: string, order: number, related: string[]): Guide =>
  parseGuide(slug, `---\n${front(slug, order, related)}\n---\n\nText.\n`);

describe("guides", () => {
  const a = guide("a-task", 2, ["b-task", "c-task"]);
  const b = guide("b-task", 1, ["a-task", "c-task"]);
  const c = guide("c-task", 3, ["a-task", "b-task"]);
  const all = [a, b, c];

  it("sorts by order and links the previous and next guide", () => {
    expect(sortGuides(all).map((item) => item.slug)).toEqual(["b-task", "a-task", "c-task"]);
    expect(neighbours(a, all)).toEqual({ previous: b, next: c });
    expect(neighbours(b, all).previous).toBeUndefined();
    expect(neighbours(c, all).next).toBeUndefined();
  });
  it("rejects bad front matter, slugs and related names", () => {
    expect(() => parseGuide("short", "---\ntitle: Short\n---\n")).toThrow(/short\.md/);
    expect(() => guidePath("Bad_Slug")).toThrow(/not a valid slug/);
    expect(() => relatedGuides(guide("x-task", 9, ["a-task", "none"]), all)).toThrow(/none/);
    expect(() => checkGuides([a, { ...b, data: { ...b.data, order: 2 } }, c])).toThrow(/order 2/);
  });
  it("gives each guide a TechArticle and a breadcrumb", () => {
    const [article, breadcrumb] = guideStructuredData({
      slug: a.slug,
      data: a.data,
      indexName: "Guides",
      imageUrl: undefined,
    });
    expect(article).toMatchObject({
      "@type": "TechArticle",
      url: "https://cogore.com/guides/a-task",
      dateModified: "2026-10-30",
    });
    expect(breadcrumb?.["@type"]).toBe("BreadcrumbList");
    const [page] = indexStructuredData({ guides: all, name: "Guides", description: "All." });
    expect(page).toMatchObject({ "@type": "CollectionPage", url: "https://cogore.com/guides" });
    expect(guideLlmsLines(all)[0]).toMatch(
      /^- \[How to b-task\]\(https:\/\/cogore\.com\/guides\/b-task\.md\)/,
    );
  });
});

describe("guide files", () => {
  const guides = readGuides();
  // The card guide is a page of its own (pages/guides/cards.astro).
  const slugs = new Set([...guides.map((item) => item.slug), "cards"]);

  it("publish the index and every guide with its update date", () => {
    expect(guides.length).toBeGreaterThanOrEqual(8);
    expect(routes().map((route) => route.path)).toEqual([
      "/guides",
      ...guides.map((item) => `/guides/${item.slug}`),
    ]);
    expect(routes().every((route) => route.type === "guide" && route.lastModified)).toBe(true);
  });
  it("link only to guides that exist, with steps and no em dash", () => {
    for (const item of guides) {
      for (const [, slug] of item.body.matchAll(/\]\(\/guides\/([a-z0-9-]+)\)/g))
        expect(slugs, `${item.slug} links to ${slug}`).toContain(slug);
      expect(item.body, item.slug).toMatch(/^## 1\. /m);
      expect(item.body.includes("\u2014"), item.slug).toBe(false);
      expect(`${item.data.metaTitle} | Cogore`.length, item.slug).toBeLessThan(60);
    }
  });
});
