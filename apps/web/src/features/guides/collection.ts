import { type CollectionEntry, getCollection } from "astro:content";
import { checkGuides, type Guide, sortGuides } from "./guides";

export interface EntryGuide extends Guide {
  entry: CollectionEntry<"guides">;
}

/** Every guide of the content collection, in index order. A bad file stops the build. */
export async function loadGuides(): Promise<EntryGuide[]> {
  const entries = await getCollection("guides");
  const guides = sortGuides(
    entries.map((entry) => ({ slug: entry.id, data: entry.data, body: entry.body ?? "", entry })),
  );
  checkGuides(guides);
  return guides;
}
