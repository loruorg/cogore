import { parseFrontmatter } from "astro/markdown";

const files = import.meta.glob<string>("../content/legal/*.md", {
  query: "?raw",
  import: "default",
  eager: true,
});

/** The date of the last edit of a legal text, from its front matter. */
export function legalUpdated(name: "privacy" | "terms"): string {
  const { frontmatter } = parseFrontmatter(files[`../content/legal/${name}.md`] ?? "");
  const { updated } = frontmatter;
  if (typeof updated !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(updated))
    throw new Error(`Legal: ${name}.md needs an "updated" date, such as "2026-01-31".`);
  return updated;
}
