import { type CollectionEntry, getCollection } from "astro:content";
import { type Post, postPath, sortPosts } from "./blog";

export interface EntryPost extends Post {
  entry: CollectionEntry<"blog">;
}

/** Every post of the content collection, newest first. A bad file name stops the build. */
export async function loadPosts(): Promise<EntryPost[]> {
  const entries = await getCollection("blog");
  return sortPosts(
    entries.map((entry) => {
      postPath(entry.id);
      return { slug: entry.id, data: entry.data, body: entry.body ?? "", entry };
    }),
  );
}
