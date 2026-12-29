import { describe, expect, it } from "vitest";
import { metadata, pageUrl, type SeoProps, type StaticSeo, scriptJson } from "./metadata";

const indexed: StaticSeo = {
  title: "Free system design game",
  description:
    "Cogore is a free system design game. Build a system, watch traffic, and fix failures with caches, queues, databases, and more. Play without an account.",
  canonicalPath: "/",
  indexPolicy: "index",
  alternates: { en: "/" },
  image: {
    path: `/og/board/${"a".repeat(64)}.png`,
    width: 1200,
    height: 630,
    alt: "A server and database circuit.",
  },
  structuredData: [{ "@context": "https://schema.org", "@type": "VideoGame", name: "Cogore" }],
};

describe("page metadata", () => {
  it("omits canonical metadata only for the shared HTTP 404 document", () => {
    const error = {
      title: "This trace goes nowhere",
      description: "Return to the Cogore board.",
      mode: "not-found" as const,
      canonicalPath: "/404",
      indexPolicy: "noindex" as const,
    };
    expect(metadata(error)).toMatchObject({ robots: "noindex, follow", canonical: undefined });
    expect(() => metadata({ ...error, canonicalPath: "/settings" })).toThrow(/404 document/);
    expect(() => metadata({ ...error, indexPolicy: "index" })).toThrow(/404 document/);
    expect(() => metadata({ ...error, canonicalPath: undefined } as unknown as SeoProps)).toThrow(
      /page path/,
    );
  });
  it("fails on a missing required page field instead of using a default", () => {
    for (const field of ["title", "description", "canonicalPath", "indexPolicy"] as const) {
      const input = { ...indexed, [field]: undefined } as unknown as SeoProps;
      expect(() => metadata(input), field).toThrow(/SEO:/);
    }
    expect(() => metadata({ ...indexed, title: " " })).toThrow(/title/);
  });

  it("emits an explicit private policy and a self canonical without indexed extras", () => {
    const output = metadata({
      title: "Settings",
      description: "Change your settings.",
      canonicalPath: "/settings",
      indexPolicy: "noindex",
    });
    expect(output).toMatchObject({
      request: false,
      robots: "noindex, follow",
      canonical: "https://cogore.com/settings",
      image: undefined,
      structured: [],
      alternates: [],
    });
  });

  it("rejects noncanonical paths, queries, fragments and external URLs", () => {
    for (const route of [
      "",
      "/map/",
      "//other.test",
      "https://other.test/map",
      "/map?q=1",
      "/map#title",
      "/../map",
      "/%2fmap",
      "/map\\test",
    ])
      expect(() => pageUrl(route), route).toThrow(/page path/);
    expect(pageUrl("/zh/play/signal-01")).toBe("https://cogore.com/zh/play/signal-01");
  });

  it("uses the page language tag and requires the exact self alternate", () => {
    for (const [locale, tag, og] of [
      ["zh", "zh-Hans", "zh_CN"],
      ["pt", "pt-BR", "pt_BR"],
    ] as const) {
      const output = metadata({
        ...indexed,
        locale,
        canonicalPath: `/${locale}/map`,
        alternates: { en: "/map", [locale]: `/${locale}/map` },
      });
      expect(output).toMatchObject({
        lang: tag,
        ogLocale: og,
        defaultUrl: "https://cogore.com/map",
      });
      expect(() =>
        metadata({
          ...indexed,
          locale,
          canonicalPath: `/${locale}/map`,
          alternates: { en: "/map", [locale]: `/${locale}` },
        }),
      ).toThrow(/own alternate/);
    }
    expect(() => metadata({ ...indexed, alternates: {} })).toThrow(/alternate/);
  });

  it("bounds indexed descriptions by Unicode characters", () => {
    for (const length of [119, 156])
      expect(() => metadata({ ...indexed, description: "字".repeat(length) })).toThrow(
        /120 to 155/,
      );
    for (const length of [120, 155])
      expect(metadata({ ...indexed, description: "𠮷".repeat(length) }).description).toHaveLength(
        length * 2,
      );
  });

  it("requires an indexed image with fixed dimensions and alternative text", () => {
    expect(() => metadata({ ...indexed, image: undefined })).toThrow(/preview image/);
    for (const patch of [
      { path: "https://other.test/image.png" },
      { width: 400 },
      { height: 400 },
      { alt: "" },
    ])
      expect(() =>
        metadata({ ...indexed, image: { ...indexed.image, ...patch } } as SeoProps),
      ).toThrow(/SEO:/);
    expect(() => metadata({ ...indexed, structuredData: [] })).toThrow(/structured data/);
  });

  it("keeps JSON data in one script when text contains HTML or separators", () => {
    const data = {
      "@context": "https://schema.org",
      "@type": "VideoGame",
      name: "</script><script>alert('x')</script>&\u2028\u2029",
    };
    const json = scriptJson(data);
    expect(json).not.toMatch(/[<>&\u2028\u2029]/);
    expect(JSON.parse(json)).toEqual(data);
    expect(() => metadata({ ...indexed, structuredData: [{ "@type": "VideoGame" }] })).toThrow(
      /schema.org/,
    );
  });

  it("limits request-time shells to their exact metadata markers", () => {
    for (const [kind, prefix] of [
      ["daily", "DAILY"],
      ["profile", "PROFILE"],
      ["share", "SHARE"],
      ["embed", "SHARE"],
    ] as const) {
      expect(
        metadata({
          mode: "request",
          kind,
          title: `COGORE_${prefix}_TITLE`,
          description: `COGORE_${prefix}_DESCRIPTION`,
        }).request,
      ).toBe(true);
      expect(() =>
        metadata({ mode: "request", kind, title: "Fallback", description: "Fallback" }),
      ).toThrow(/exact metadata markers/);
    }
  });

  it("takes the author's description, image URL and JSON-LD for a blog post", () => {
    const post = {
      ...indexed,
      mode: "article" as const,
      title: "Cache hit ratio",
      description: "Short.",
      canonicalPath: "/blog/cache-hit-ratio",
      alternates: { en: "/blog/cache-hit-ratio" },
      image: { url: "https://images.example/cover.jpg", alt: "A cache." },
      structuredData: [],
      authorStructuredData: '{"@context":"https://schema.org","@graph":[]}',
      article: { published: "2026-10-30", modified: "2026-10-31", tags: ["caching"] },
      feed: { title: "Cogore blog", path: "/blog/rss.xml" },
    };
    expect(metadata(post)).toMatchObject({
      type: "article",
      image: { url: "https://images.example/cover.jpg", alt: "A cache." },
      structured: [post.authorStructuredData],
      article: { published: "2026-10-30", modified: "2026-10-31", tags: ["caching"] },
      feed: { title: "Cogore blog", url: "https://cogore.com/blog/rss.xml" },
    });
    expect(() => metadata({ ...post, image: { url: "/blog/a.png", alt: "A." } })).toThrow(
      /absolute http/,
    );
    expect(() =>
      metadata({ ...indexed, image: { url: "https://images.example/a.png", alt: "A." } } as never),
    ).toThrow(/article mode/);
    expect(() => metadata({ ...post, feed: { title: "Feed", path: "https://x.test/a" } })).toThrow(
      /site path/,
    );
    expect(metadata(indexed)).toMatchObject({
      type: "website",
      article: undefined,
      feed: undefined,
    });
  });
});
