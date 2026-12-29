import path from "../../../../packages/content/core/path.json";
import english from "../../../../packages/i18n/messages/en.json";
import { shippedBossIds } from "./boss-content";

/** The core path: the one gated route through the game, in chapters. */
export interface CoreChapter {
  id: string;
  title: string;
  blurb: string;
  levels: string[];
  boss: string;
  opensWorlds: string[];
}

/** Chapter titles and blurbs are catalog keys: `chapter.<id>.title` and `chapter.<id>.blurb`. */
const words = english as Record<string, string | undefined>;

let shipped: ReadonlySet<string> | undefined;
/** The core bosses in the content pack of this build. */
function shippedBosses(): ReadonlySet<string> {
  shipped ??= new Set(shippedBossIds());
  return shipped;
}

/**
 * Chapters with only the levels that ship in this build. Empty chapters drop out.
 * A boss ships in the content pack, not as a level, so the bosses of the pack count
 * as available. A missing boss drops out; the last level of its chapter is the boss.
 */
export function corePath(
  available: ReadonlySet<string>,
  bosses: ReadonlySet<string> = shippedBosses(),
): CoreChapter[] {
  const has = (id: string) => available.has(id) || bosses.has(id);
  const used = new Set<string>();
  return path.chapters.flatMap((chapter) => {
    const levels = chapter.levels.filter((id) => has(id) && !used.has(id));
    for (const id of levels) used.add(id);
    if (!levels.length) return [];
    return [
      {
        id: chapter.id,
        title: words[`chapter.${chapter.id}.title`] ?? chapter.id,
        blurb: words[`chapter.${chapter.id}.blurb`] ?? "",
        levels,
        boss: levels.includes(chapter.boss) ? chapter.boss : (levels.at(-1) ?? chapter.boss),
        opensWorlds: chapter.opensWorlds,
      },
    ];
  });
}

/** The level after `id` on the core path, or null. */
export function nextOnPath(chapters: CoreChapter[], id: string): string | null {
  const order = chapters.flatMap((chapter) => chapter.levels);
  const index = order.indexOf(id);
  return index >= 0 ? (order[index + 1] ?? null) : null;
}
