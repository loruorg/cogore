import { problemPath } from "../../features/code/problem";
import { readProblems } from "../../features/code/problems";
import { changedOn } from "../changed-on";
import type { RouteSource } from "../routes-shared";

/**
 * Code practice problem pages (`/code/{id}`). The list (`/code`) is a site page
 * (site-pages.json). Practice pages (`/code/{id}/practice`) are tool pages: noindex.
 */
export const routes: RouteSource = () => {
  return readProblems().map((problem) => ({
    path: problemPath(problem.id),
    locale: "en" as const,
    type: "code" as const,
    indexPolicy: "index" as const,
    ...changedOn(`packages/content/code/${problem.id}.json`),
  }));
};
