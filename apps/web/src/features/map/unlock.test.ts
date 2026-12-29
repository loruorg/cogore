import { expect, test } from "vitest";
import path from "../../../../../packages/content/core/path.json";
import type { CoreChapter } from "../../lib/core-path";
import { mapUnlocks } from "./unlock";

/** The chapters exactly as `path.json` lists them. */
const chapters: CoreChapter[] = path.chapters.map((chapter) => ({
  id: chapter.id,
  title: chapter.id,
  blurb: "",
  levels: chapter.levels,
  boss: chapter.boss,
  opensWorlds: chapter.opensWorlds,
}));
const core = chapters.flatMap((chapter) => chapter.levels);
const passedUpTo = (count: number) => {
  const passed = new Set(core.slice(0, count));
  return (id: string) => passed.has(id);
};

test("a new player sees only the first core level open and the chapter 1 worlds", () => {
  const unlocks = mapUnlocks(chapters, () => false, false);
  expect(unlocks.next).toBe(core[0]);
  expect(unlocks.current).toBe(0);
  expect(unlocks.state(core[0] ?? "", "signal")).toBe("next");
  for (const id of core.slice(1)) expect(unlocks.state(id, "")).toBe("locked");
  const open = path.chapters.flatMap((chapter) => chapter.opensWorlds).filter(unlocks.worldOpen);
  expect(open).toEqual(path.chapters[0]?.opensWorlds);
  expect(unlocks.state("cache-05", "cache")).toBe("locked");
  expect(unlocks.state("signal-06", "signal")).toBe("open");
});

test("core levels open as a passed prefix and worlds open when their chapter is reached", () => {
  const first = path.chapters[0]?.levels.length ?? 0;
  // The last level of chapter 1 is next: chapter 2 and its worlds stay closed.
  let unlocks = mapUnlocks(chapters, passedUpTo(first - 1), false);
  expect(unlocks.chapterOpen(1)).toBe(false);
  expect(unlocks.worldOpen("cache")).toBe(false);
  // Passing the chapter 1 boss reaches chapter 2, which opens Cache.
  unlocks = mapUnlocks(chapters, passedUpTo(first), false);
  expect(unlocks.current).toBe(1);
  expect(unlocks.chapterOpen(1)).toBe(true);
  expect(unlocks.worldOpen("cache")).toBe(true);
  expect(unlocks.worldOpen("scale")).toBe(false);
  // A level passed out of order does not open the levels before it.
  const gap = new Set([core[0], core[2]]);
  unlocks = mapUnlocks(chapters, (id) => gap.has(id), false);
  expect(unlocks.next).toBe(core[1]);
  expect(unlocks.state(core[2] ?? "", "")).toBe("passed");
  expect(unlocks.state(core[3] ?? "", "")).toBe("locked");
});

test("every chapter opens exactly the worlds that path.json names", () => {
  for (const [index, chapter] of path.chapters.entries()) {
    const start = path.chapters.slice(0, index).reduce((sum, item) => sum + item.levels.length, 0);
    const unlocks = mapUnlocks(chapters, passedUpTo(start), false);
    for (const later of path.chapters.slice(index + 1))
      for (const world of later.opensWorlds) expect(unlocks.worldOpen(world)).toBe(false);
    for (const world of chapter.opensWorlds) expect(unlocks.worldOpen(world)).toBe(true);
    expect(unlocks.opensIn(chapter.opensWorlds[0] ?? "")).toBe(index);
  }
});

test("after the core path, or with all levels opened by the player, everything is open", () => {
  const done = mapUnlocks(chapters, () => true, false);
  expect(done.next).toBeNull();
  expect(done.current).toBe(-1);
  const all = mapUnlocks(chapters, () => false, true);
  for (const unlocks of [done, all]) {
    for (const chapter of path.chapters) {
      for (const world of chapter.opensWorlds) expect(unlocks.worldOpen(world)).toBe(true);
    }
    expect(unlocks.state("quorum-12", "quorum")).not.toBe("locked");
  }
  expect(all.state(core.at(-1) ?? "", "")).toBe("open");
});
