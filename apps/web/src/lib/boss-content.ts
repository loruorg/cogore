// Build only: the core bosses from the content pack.
import { type CatalogDefaults, propertyDefaults } from "@cogore/board";
import type { Messages } from "@cogore/i18n";
import type { CorePack, LocalePack } from "@cogore/schema";
import english from "../../../../packages/i18n/messages/en.json";
import { bossChallenge, bossWords } from "../features/challenges/stage-flow";
import type { MapLevel } from "../features/map/LevelMap";
import { challengeArtwork } from "./challenge-artwork";
import { challengeCatalog } from "./challenge-catalog";
import { readContent } from "./content";
import { readPathContent } from "./path-content";

type Content = { core: Pick<CorePack, "bosses">; text: Pick<LocalePack, "bosses"> };

/** The boss IDs that ship in this pack, in path order of the pack keys. */
export function shippedBossIds(content: Content | undefined = readContent()): string[] {
  return Object.keys(content?.core?.bosses ?? {});
}

/** Map rows for the bosses: the map and the core path link to `/play/<boss>`. */
export function readBossLevels(): MapLevel[] {
  const { core, text } = readContent();
  return Object.values(core.bosses ?? {}).map((boss) => {
    const first = boss.spec.stages[0].level;
    const words = text.bosses?.[boss.spec.id];
    if (!words) throw new Error(`Boss text is missing: ${boss.spec.id}`);
    return {
      id: boss.spec.id,
      title: words.title,
      world: first.world,
      order: first.order,
      type: first.type,
      difficulty: first.difficulty,
      concepts: [...new Set(boss.spec.stages.flatMap((stage) => stage.level.concepts))],
      brief: words.brief,
    };
  });
}

/**
 * Page props for `/play/<boss>`. `next` names the level after the boss on the core path;
 * the caller passes it, because the path order lives in `core-path.ts`.
 */
export function bossPages(next: (id: string) => string | null) {
  const { core, text } = readContent();
  const messages = english as Messages;
  const titles = new Map<string, string>([
    ...Object.entries(text.levels).map(([id, words]): [string, string] => [id, words.title]),
    ...readPathContent(core).map((row): [string, string] => [row.level.spec.id, row.words.title]),
  ]);
  return Object.values(core.bosses ?? {}).map((boss) => {
    const id = boss.spec.id;
    const words = text.bosses?.[id];
    if (!words) throw new Error(`Boss text is missing: ${id}`);
    const challenge = bossChallenge(boss);
    const catalog = challengeCatalog(core, [challenge]);
    const defaults = Object.fromEntries(
      catalog.map((part) => [part.id, propertyDefaults(part)]),
    ) as CatalogDefaults;
    const first = boss.spec.stages[0];
    const after = next(id);
    return {
      params: { name: id.slice("boss-".length) },
      props: {
        kind: "boss" as const,
        challenge,
        words: bossWords(words),
        prices: core.prices,
        catalog,
        defaults,
        contentVersion: core.contentVersion,
        simVersion: core.simVersion,
        locale: "en" as const,
        messages,
        artwork: challengeArtwork(first.level.given, catalog, messages, first.level),
        prerequisites: [],
        back: { href: "/map", label: messages["nav.map"] },
        // A failed stage links each tested idea to the level that taught it.
        review: Object.entries(boss.spec.reviewLevels).flatMap(([concept, level]) =>
          level ? [{ concept, title: titles.get(level) ?? level, href: `/play/${level}` }] : [],
        ),
        next: after ? { title: titles.get(after) ?? after, href: `/play/${after}` } : null,
      },
    };
  });
}
