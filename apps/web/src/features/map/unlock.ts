import type { CoreChapter } from "../../lib/core-path";

export type LevelState = "passed" | "next" | "open" | "locked";

/** What the map shows as open, from the core path rules in `packages/content/core/path.json`. */
export interface Unlocks {
  /** Core level ids in path order. */
  core: readonly string[];
  /** The first core level that is not passed, or null when the core path is done. */
  next: string | null;
  /** The chapter that holds `next`, or -1 when the core path is done. */
  current: number;
  /** The path position of the first level of each chapter. */
  starts: readonly number[];
  chapterOpen(index: number): boolean;
  /** The chapter that opens a depth world, or -1 when no chapter names it. */
  opensIn(world: string): number;
  worldOpen(world: string): boolean;
  /** State of a level: core levels by the path, depth levels by their world. */
  state(id: string, world: string): LevelState;
}

/**
 * Core levels open one by one: the passed prefix plus the first level that is not passed
 * (`contiguousPassPrefix`). A depth world opens when the player reaches the chapter that
 * names it (`chapterEntry`). After the last core level, everything is open
 * (`allCorePassed`). `openAll` is the player's own choice to skip the gates.
 */
export function mapUnlocks(
  chapters: readonly CoreChapter[],
  passed: (id: string) => boolean,
  openAll: boolean,
): Unlocks {
  const core = chapters.flatMap((chapter) => chapter.levels);
  const next = core.find((id) => !passed(id)) ?? null;
  const reached = next === null ? core.length : core.indexOf(next);
  const done = next === null;
  const starts: number[] = [];
  let count = 0;
  for (const chapter of chapters) {
    starts.push(count);
    count += chapter.levels.length;
  }
  const current = next ? chapters.findIndex((chapter) => chapter.levels.includes(next)) : -1;
  const chapterOpen = (index: number) => openAll || done || (starts[index] ?? 0) <= reached;
  const opensIn = (world: string) =>
    chapters.findIndex((chapter) => chapter.opensWorlds.includes(world));
  const worldOpen = (world: string) => {
    const chapter = opensIn(world);
    return chapter < 0 || chapterOpen(chapter);
  };
  const state = (id: string, world: string): LevelState => {
    if (passed(id)) return "passed";
    const position = core.indexOf(id);
    if (position >= 0) {
      if (id === next) return "next";
      return openAll || position <= reached ? "open" : "locked";
    }
    return worldOpen(world) ? "open" : "locked";
  };
  return { core, next, current, starts, chapterOpen, opensIn, worldOpen, state };
}
