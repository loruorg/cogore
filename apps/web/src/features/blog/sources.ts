import { parseFrontmatter } from "astro/markdown";
import type { Post } from "./blog";
import { postSchema } from "./schema";

const files = import.meta.glob<string>("../../content/blog/*.md", {
  query: "?raw",
  import: "default",
  eager: true,
});

/** Reads one post file. The pages read the same files through `astro:content`. */
export function parsePost(slug: string, text: string): Post {
  const { frontmatter, content } = parseFrontmatter(text);
  const parsed = postSchema.safeParse(frontmatter);
  if (!parsed.success)
    throw new Error(`Blog: the front matter of ${slug}.md is not valid. ${parsed.error.message}`);
  return { slug, data: parsed.data, body: content };
}

/**
 * Every post, for the route list (sitemap, index policy). Route sources run outside the
 * Astro content layer (unit tests), so this reads the files directly.
 */
export function readPosts(): Post[] {
  return Object.entries(files).map(([file, text]) =>
    parsePost(file.slice(file.lastIndexOf("/") + 1).replace(/\.md$/, ""), text),
  );
}
