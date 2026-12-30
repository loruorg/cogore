import { existsSync } from "node:fs";
import { resolve } from "node:path";
import { changedOn } from "../changed-on";
import { readContent } from "../content";
import type { RouteSource } from "../routes-shared";

/** Concept pages (`/learn`, `/learn/{id}`) and comparison pages (`/vs/{id}`) of the pack. */
export const routes: RouteSource = () => {
  // The site build always has a pack (every read page needs it). A unit test of the route
  // contract runs without one; it then gets no concept routes.
  const packs = process.env.COGORE_CONTENT_PACKS_DIR ?? "public/packs";
  if (!existsSync(resolve(packs, "manifest.json"))) return [];
  const { core, text } = readContent();
  const page = (path: string, type: "concept" | "comparison", ...sources: string[]) => ({
    path,
    locale: "en" as const,
    type,
    indexPolicy: "index" as const,
    ...changedOn(...sources),
  });
  const files = (folder: string, id: string) => [
    `packages/content/${folder}/${id}.json`,
    `packages/content/text/en/${folder}/${id}.json`,
  ];
  return [
    page("/learn", "concept", "packages/content/concepts/", "packages/content/text/en/concepts/"),
    ...Object.keys(core.concepts)
      .filter((id) => text.concepts[id])
      .map((id) => page(`/learn/${id}`, "concept", ...files("concepts", id))),
    ...Object.keys(core.comparisons)
      .filter((id) => text.comparisons[id])
      .map((id) => page(`/vs/${id}`, "comparison", ...files("comparisons", id))),
  ];
};
