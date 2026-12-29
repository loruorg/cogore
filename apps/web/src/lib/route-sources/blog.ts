import { BLOG_PATH, isoDay, modifiedDate, postPath, sortPosts } from "../../features/blog/blog";
import { readPosts } from "../../features/blog/sources";
import type { RouteSource } from "../routes-shared";

/**
 * The blog (`/blog`, `/blog/{slug}`). With no post the index is noindex, so it stays out
 * of the sitemap. List pages after the first (`/blog/page/{n}`) are noindex.
 */
export const routes: RouteSource = () => {
  const posts = sortPosts(readPosts());
  const newest = posts
    .map((post) => isoDay(modifiedDate(post.data)))
    .sort()
    .at(-1);
  return [
    {
      path: BLOG_PATH,
      locale: "en" as const,
      type: "blog" as const,
      indexPolicy: newest ? ("index" as const) : ("noindex" as const),
      ...(newest ? { lastModified: newest } : {}),
    },
    ...posts.map((post) => ({
      path: postPath(post.slug),
      locale: "en" as const,
      type: "blog" as const,
      indexPolicy: "index" as const,
      lastModified: isoDay(modifiedDate(post.data)),
    })),
  ];
};
