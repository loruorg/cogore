import { parseFrontmatter } from "astro/markdown";
import { checkGuides, type Guide, sortGuides } from "./guides";
import { guideSchema } from "./schema";

const files = import.meta.glob<string>("../../content/guides/*.md", {
  query: "?raw",
  import: "default",
  eager: true,
});

/** Reads one guide file. The pages read the same files through `astro:content`. */
export function parseGuide(slug: string, text: string): Guide {
  const { frontmatter, content } = parseFrontmatter(text);
  const parsed = guideSchema.safeParse(frontmatter);
  if (!parsed.success)
    throw new Error(`Guides: the front matter of ${slug}.md is not valid. ${parsed.error.message}`);
  return { slug, data: parsed.data, body: content };
}

let cache: Guide[] | undefined;
/**
 * Every guide in index order, for the route list, the sitemap and llms.txt. Route sources
 * run outside the Astro content layer (unit tests), so this reads the files directly.
 */
export function readGuides(): Guide[] {
  if (cache) return cache;
  const guides = sortGuides(
    Object.entries(files).map(([file, text]) =>
      parseGuide(file.slice(file.lastIndexOf("/") + 1).replace(/\.md$/, ""), text),
    ),
  );
  checkGuides(guides);
  cache = guides;
  return guides;
}
