import { catalogForLevel } from "@cogore/content";
import type { BuiltLevel, LevelText, PartSpec, PriceTable } from "@cogore/schema";
import { readBossLevels } from "../../lib/boss-content";
import { readContent } from "../../lib/content";
import { corePath, nextOnPath } from "../../lib/core-path";
import { readPathContent } from "../../lib/path-content";

/** The fields that place a level and relate it to others. */
export interface LevelRef {
  id: string;
  title: string;
  type: string;
  world: string;
  order: number;
  concepts: readonly string[];
}

/** Where a level sits: its number on the core path, else its world and number. */
export type Where =
  | { kind: "core"; number: number; total: number }
  | { kind: "world"; world: string; number: number };

export interface RelatedLevel extends LevelRef {
  reason: "next" | "concept" | "world";
  where: Where;
  /** `/l/{id}` for a level. A core boss has no level page: it links to `/play/{id}`. */
  href: string;
  boss: boolean;
}

export interface LevelPageData {
  level: BuiltLevel;
  words: LevelText;
  /** The parts that the static board picture needs. */
  catalog: PartSpec[];
  /** The price table of the level, so host zones show their monthly price. */
  prices?: PriceTable;
  where: Where;
  related: RelatedLevel[];
}

export function whereOf(
  ref: Pick<LevelRef, "id" | "world" | "order">,
  core: readonly string[],
): Where {
  const index = core.indexOf(ref.id);
  return index >= 0
    ? { kind: "core", number: index + 1, total: core.length }
    : { kind: "world", world: ref.world, number: ref.order };
}

/** The next level: next on the core path, else the next level in the same world. */
export function nextLevel(
  ref: Pick<LevelRef, "id" | "world" | "order">,
  all: readonly Pick<LevelRef, "id" | "world" | "order">[],
  onPath: string | null,
): string | null {
  if (onPath) return onPath;
  return (
    all
      .filter((other) => other.world === ref.world && other.order > ref.order)
      .sort((a, b) => a.order - b.order)[0]?.id ?? null
  );
}

/**
 * Up to `limit` related levels, in this order: the next level, levels that teach a
 * concept of this level, then the nearest levels in the same world.
 */
export function relatedLevels<T extends LevelRef>(
  ref: LevelRef,
  all: readonly T[],
  next: string | null,
  limit = 6,
): (T & { reason: RelatedLevel["reason"] })[] {
  const picked = new Map<string, T & { reason: RelatedLevel["reason"] }>();
  const add = (level: T | undefined, reason: RelatedLevel["reason"]) => {
    if (!level || level.id === ref.id || picked.has(level.id) || picked.size >= limit) return;
    picked.set(level.id, { ...level, reason });
  };
  add(
    all.find((level) => level.id === next),
    "next",
  );
  const concepts = new Set(ref.concepts.map((concept) => concept.toLowerCase()));
  const byPlace = (a: T, b: T) => a.world.localeCompare(b.world) || a.order - b.order;
  for (const level of [...all].sort(byPlace))
    if (level.concepts.some((concept) => concepts.has(concept.toLowerCase())))
      add(level, "concept");
  const world = all
    .filter((level) => level.world === ref.world)
    .sort(
      (a, b) => Math.abs(a.order - ref.order) - Math.abs(b.order - ref.order) || a.order - b.order,
    );
  for (const level of world) add(level, "world");
  return [...picked.values()];
}

/** Concept ids ("data-placement") and phrases ("pub/sub") as readable names. */
export function conceptName(concept: string): string {
  const text = /^[a-z0-9]+(?:-[a-z0-9]+)+$/.test(concept) ? concept.replaceAll("-", " ") : concept;
  return /^[a-z]/.test(text) ? text.charAt(0).toUpperCase() + text.slice(1) : text;
}

let pages: LevelPageData[] | undefined;

/** Build only. Every level of the pack and of the path subpacks, with its page data. */
export function readLevelPages(): LevelPageData[] {
  if (pages) return pages;
  const { core, text } = readContent();
  const rows: Omit<LevelPageData, "where" | "related">[] = Object.values(core.levels).map(
    (level) => {
      const words = text.levels[level.spec.id];
      if (!words) throw new Error(`Level text is missing: ${level.spec.id}`);
      const types = new Set(level.spec.given.parts.map((part) => part.type));
      return {
        level,
        words,
        catalog: Object.values(catalogForLevel(core, level.spec).parts).filter((part) =>
          types.has(part.id),
        ),
        ...(core.prices[level.spec.priceTable]
          ? { prices: core.prices[level.spec.priceTable] }
          : {}),
      };
    },
  );
  for (const path of readPathContent(core))
    rows.push({ level: path.level, words: path.words, catalog: path.catalog });
  const refs: LevelRef[] = rows.map(({ level, words }) => ({
    id: level.spec.id,
    title: words.title,
    type: level.spec.type,
    world: level.spec.world,
    order: level.spec.order,
    concepts: level.spec.concepts,
  }));
  const chapters = corePath(new Set(refs.map((ref) => ref.id)));
  const coreIds = chapters.flatMap((chapter) => chapter.levels);
  // A boss can be the next step on the core path. It plays as a stage flow and has no
  // level page, so it is only ever the "next" link, and that link opens Play.
  const bosses = new Map(readBossLevels().map((boss) => [boss.id, boss]));
  pages = rows.map((row, index) => {
    const ref = refs[index] as LevelRef;
    const next = nextLevel(ref, refs, nextOnPath(chapters, ref.id));
    const boss = next ? bosses.get(next) : undefined;
    return {
      ...row,
      where: whereOf(ref, coreIds),
      related: relatedLevels(ref, boss ? [...refs, boss] : refs, next).map((level) => ({
        ...level,
        where: whereOf(level, coreIds),
        href: bosses.has(level.id) ? `/play/${level.id}` : `/l/${level.id}`,
        boss: bosses.has(level.id),
      })),
    };
  });
  return pages;
}
