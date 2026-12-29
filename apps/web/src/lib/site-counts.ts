import { locales } from "@cogore/i18n";
import { drills } from "@cogore/study/drill";
import { labs } from "../features/labs/registry";
import { studyContent } from "../features/study/content";
import { readBossLevels } from "./boss-content";
import { readLevelMap } from "./map-content";

/**
 * Build only. Every count that the site states about itself comes from here, and from the
 * content of this build. `site-counts.test.ts` checks the pages and the README against it.
 */
export interface SiteCounts {
  /** Playable board levels, with the bosses. */
  levels: number;
  worlds: number;
  lessons: number;
  paths: number;
  courses: number;
  labs: number;
  cases: number;
  drills: number;
  /** Languages of the interface. The lessons and levels are in English. */
  languages: number;
}
let counts: SiteCounts | undefined;
export function siteCounts(): SiteCounts {
  if (counts) return counts;
  const levels = [...readLevelMap(), ...readBossLevels()];
  const { lessons, paths, courses, cases } = studyContent();
  counts = {
    levels: levels.length,
    worlds: new Set(levels.map((level) => level.world)).size,
    lessons: lessons.length,
    paths: paths.length,
    courses: courses.length,
    labs: labs.length,
    cases: cases.length,
    drills: drills.length,
    languages: locales.length,
  };
  return counts;
}
