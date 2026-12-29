import { type MessageKey, translator } from "../../lib/i18n-core";
import { worldName } from "../../lib/worlds";
import { conceptTitles } from "../read/learn-data";
import { readLevelPages, type Where } from "../read/level-data";

/** A board level that a problem names, as a link to its level page. */
export interface LevelLink {
  id: string;
  title: string;
  href: string;
  /** The level type and its place: "Build · Level 4 of 41". */
  meta: string;
}

const t = translator();
const whereText = (where: Where) =>
  where.kind === "core"
    ? t("read.whereCore", { number: where.number, total: where.total })
    : t("read.whereWorld", {
        world: worldName(where.world),
        number: String(where.number).padStart(2, "0"),
      });

/** A concept page link. */
export interface ConceptLink {
  id: string;
  title: string;
  href: string;
}

let levels: Map<string, LevelLink> | undefined;

/** Build only. The level pages of the given ids, in the given order. Unknown ids drop out. */
export function levelLinks(ids: readonly string[]): LevelLink[] {
  levels ??= new Map(
    readLevelPages().map((page) => [
      page.level.spec.id,
      {
        id: page.level.spec.id,
        title: page.words.title,
        href: `/l/${page.level.spec.id}`,
        meta: [t(`level.type.${page.level.spec.type}` as MessageKey), whereText(page.where)].join(
          " · ",
        ),
      },
    ]),
  );
  return ids.flatMap((id) => {
    const link = levels?.get(id);
    return link ? [link] : [];
  });
}

/** Build only. The concept pages of the given ids. Unknown ids drop out. */
export function conceptLinks(ids: readonly string[]): ConceptLink[] {
  const titles = conceptTitles();
  return ids.flatMap((id) => {
    const title = titles.get(id);
    return title ? [{ id, title, href: `/learn/${id}` }] : [];
  });
}
