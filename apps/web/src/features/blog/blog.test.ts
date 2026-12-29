import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { routes } from "../../lib/route-sources/blog";
import {
  authorSchema,
  listPath,
  type Post,
  pageCount,
  pageOf,
  plainText,
  postImage,
  postPath,
  postStructuredData,
  readingMinutes,
  relatedPosts,
  rssDocument,
  sortPosts,
} from "./blog";
import { parsePost } from "./sources";

const fixture = readFileSync(
  new URL("../../../../../tests/fixtures/blog/every-key.md", import.meta.url),
  "utf8",
);
const post = (slug: string, front: string, body = "Text.") =>
  parsePost(slug, `---\n${front}\n---\n\n${body}\n`);
const short = (slug: string, day: string, tags = "[]") =>
  post(slug, `title: ${slug}\ndescription: About ${slug}.\npublishDate: ${day}\ntags: ${tags}`);

describe("blog posts", () => {
  it("accepts every front matter key and ignores unknown keys", () => {
    const { data, body } = parsePost("every-key", fixture);
    expect(data.title).toBe("Cache hit ratio: what 90% really buys you");
    expect(data.publishDate.toISOString()).toBe("2026-10-30T00:00:00.000Z");
    expect(data.updatedDate?.toISOString()).toBe("2026-10-31T00:00:00.000Z");
    expect(data.tags).toEqual(["caching", "databases", "capacity"]);
    expect(data.faq).toHaveLength(2);
    expect(data.author).toBe("Cogore team");
    expect(data.image).toBe("/blog/every-key/cover.png");
    expect(data.image_alt).toMatch(/^A cache/);
    expect(JSON.parse(data.schema_json ?? "")).toHaveProperty("@graph");
    expect(data).not.toHaveProperty("slug");
    expect(body).toMatch(/^\s*A cache in front/);
  });
  it("takes quoted dates, empty optional keys and no tags", () => {
    const { data } = post(
      "plain",
      'title: Plain\ndescription: Short.\npublishDate: "2026-11-02"\nupdatedDate:\nauthor:\nimage: ""\nfaq:',
    );
    expect(data.publishDate.toISOString().slice(0, 10)).toBe("2026-11-02");
    expect(data.updatedDate).toBeNull();
    expect(data.tags).toEqual([]);
    expect(data.faq).toEqual([]);
    expect(data.author).toBeUndefined();
    expect(postImage(data)).toBeUndefined();
  });
  it("names the file when the front matter is not valid", () => {
    expect(() => post("broken", "description: No title.\npublishDate: 2026-11-02")).toThrow(
      /broken\.md/,
    );
    expect(() => post("late", "title: T\ndescription: D\npublishDate: soon")).toThrow(/late\.md/);
  });
  it("uses the file name as the page path", () => {
    expect(postPath("cache-hit-ratio")).toBe("/blog/cache-hit-ratio");
    expect(() => postPath("two words")).toThrow(/not a valid slug/);
    expect(() => postPath("a.b")).toThrow(/not a valid slug/);
    expect(listPath(1)).toBe("/blog");
    expect(listPath(3)).toBe("/blog/page/3");
  });
  it("lists the newest first, 20 to a page", () => {
    const posts = Array.from({ length: 41 }, (_, index) =>
      short(`p${index}`, `2026-01-${String((index % 28) + 1).padStart(2, "0")}`),
    );
    const sorted = sortPosts(posts);
    expect(sorted[0]?.data.publishDate >= (sorted[1]?.data.publishDate ?? 0)).toBe(true);
    expect(pageCount(0)).toBe(1);
    expect(pageCount(20)).toBe(1);
    expect(pageCount(41)).toBe(3);
    expect(pageOf(sorted, 3)).toHaveLength(1);
  });
  it("puts posts with shared tags first among the related posts", () => {
    const main = short("main", "2026-03-01", "[caching]");
    const posts: Post[] = [
      main,
      short("newest", "2026-04-01"),
      short("tagged", "2026-01-01", "[Caching]"),
      short("older", "2026-02-01"),
    ];
    expect(relatedPosts(main, posts, 2).map((other) => other.slug)).toEqual(["tagged", "newest"]);
  });
  it("counts reading time in whole minutes", () => {
    expect(readingMinutes("")).toBe(1);
    expect(readingMinutes("word ".repeat(1150))).toBe(5);
    expect(readingMinutes("[link text](https://example.com/a/long/path)")).toBe(1);
  });
  it("turns an em dash into a spaced hyphen", () => {
    expect(plainText("Caches \u2014 and queues")).toBe("Caches - and queues");
  });
  it("takes a site path or an http(s) URL as the image", () => {
    const { data } = parsePost("every-key", fixture);
    expect(postImage(data)).toEqual({
      src: "/blog/every-key/cover.png",
      url: "https://cogore.com/blog/every-key/cover.png",
      alt: "A cache in front of a database, with hits and misses.",
    });
    expect(postImage({ ...data, image: "https://cdn.example/a.png" })?.url).toBe(
      "https://cdn.example/a.png",
    );
    expect(postImage({ ...data, image: "cover.png" })).toBeUndefined();
    expect(postImage({ ...data, image: "//cdn.example/a.png" })).toBeUndefined();
  });
});

describe("blog structured data", () => {
  const { data } = parsePost("every-key", fixture);
  const image = postImage(data);
  it("prints valid author JSON-LD and drops invalid JSON", () => {
    expect(authorSchema('{"a":"</script>"}', "x")).toBe('{"a":"<\\/script>"}');
    expect(authorSchema("{not json", "x")).toBeUndefined();
    expect(authorSchema(undefined, "x")).toBeUndefined();
  });
  it("adds only a missing breadcrumb to the author JSON-LD", () => {
    const authorJson = authorSchema(data.schema_json, "every-key");
    expect(
      postStructuredData({ slug: "every-key", data, image, blogName: "B", authorJson }),
    ).toEqual([]);
    const records = postStructuredData({
      slug: "every-key",
      data,
      image,
      blogName: "B",
      authorJson: '{"@context":"https://schema.org","@type":"Article"}',
    });
    expect(records.map((record) => record["@type"])).toEqual(["BreadcrumbList"]);
  });
  it("makes BlogPosting, FAQPage and BreadcrumbList with no author JSON-LD", () => {
    const records = postStructuredData({
      slug: "every-key",
      data,
      image,
      blogName: "Cogore blog",
      authorJson: undefined,
    });
    expect(records.map((record) => record["@type"])).toEqual([
      "BlogPosting",
      "FAQPage",
      "BreadcrumbList",
    ]);
    expect(records[0]).toMatchObject({
      datePublished: "2026-10-30",
      dateModified: "2026-10-31",
      image: "https://cogore.com/blog/every-key/cover.png",
      author: { "@type": "Person", name: "Cogore team" },
      url: "https://cogore.com/blog/every-key",
    });
  });
});

describe("blog feed and routes", () => {
  it("writes an RSS feed with escaped text, also with no post", () => {
    const feed = rssDocument(
      [post("a-b", "title: A & B\ndescription: <x>\npublishDate: 2026-11-01")],
      {
        title: "Cogore blog",
        description: "Posts.",
      },
    );
    expect(feed).toContain("<title>A &amp; B</title>");
    expect(feed).toContain("<description>&lt;x&gt;</description>");
    expect(feed).toContain("<link>https://cogore.com/blog/a-b</link>");
    expect(feed).toContain("<pubDate>Sun, 01 Nov 2026 00:00:00 GMT</pubDate>");
    const empty = rssDocument([], { title: "Cogore blog", description: "Posts." });
    expect(empty).not.toContain("<item>");
    expect(empty).toContain("</rss>");
  });
  it("keeps the blog index out of the sitemap while it has no post", () => {
    const list = routes();
    const index = list.find((route) => route.path === "/blog");
    expect(index?.indexPolicy).toBe(list.length > 1 ? "index" : "noindex");
    for (const route of list.slice(1))
      expect(route).toMatchObject({ type: "blog", indexPolicy: "index" });
  });
});
