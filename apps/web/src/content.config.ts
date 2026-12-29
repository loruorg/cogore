import { defineCollection } from "astro:content";
import { glob } from "astro/loaders";
import { postSchema } from "./features/blog/schema";
import { guideSchema } from "./features/guides/schema";

/**
 * Blog posts: one Markdown file per post, `src/content/blog/{slug}.md`. The file name is
 * the slug and the page is `/blog/{slug}`. A `slug` key in the front matter changes nothing.
 */
const blog = defineCollection({
  loader: glob({
    base: "./src/content/blog",
    pattern: "*.md",
    generateId: ({ entry }) => entry.replace(/\.md$/, ""),
  }),
  schema: postSchema,
});

/**
 * Guides: one Markdown file per task, `src/content/guides/{slug}.md`. The file name is the
 * slug and the page is `/guides/{slug}`. Guides are English only.
 */
const guides = defineCollection({
  loader: glob({
    base: "./src/content/guides",
    pattern: "*.md",
    generateId: ({ entry }) => entry.replace(/\.md$/, ""),
  }),
  schema: guideSchema,
});

export const collections = { blog, guides };
