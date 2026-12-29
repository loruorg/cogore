import type { MessageKey } from "@cogore/i18n";
import type { Lesson } from "@cogore/study";
import { readLevelMap } from "../../../lib/map-content";
import { problemPath } from "../../code/problem";
import { readProblems } from "../../code/problems";
import { conceptTitles } from "../../read/learn-data";

export interface RelatedLink {
  title: string;
  href: string;
  kind: MessageKey;
}
let titles: Record<"levels" | "code", ReadonlyMap<string, string>> | undefined;

/** Board levels, code problems and concepts that go with a lesson. Unknown IDs drop out. */
export function relatedLinks(related: Lesson["related"]): RelatedLink[] {
  if (!related) return [];
  titles ??= {
    levels: new Map(readLevelMap().map(({ id, title }) => [id, title])),
    code: new Map(readProblems().map(({ id, title }) => [id, title])),
  };
  const links = (
    ids: readonly string[] | undefined,
    names: ReadonlyMap<string, string>,
    href: (id: string) => string,
    kind: MessageKey,
  ) =>
    (ids ?? []).flatMap((id) => {
      const title = names.get(id);
      return title ? [{ title, href: href(id), kind }] : [];
    });
  return [
    ...links(related.levels, titles.levels, (id) => `/play/${id}`, "study.kind.level"),
    ...links(related.code, titles.code, problemPath, "study.kind.code"),
    ...links(related.concepts, conceptTitles(), (id) => `/learn/${id}`, "study.kind.concept"),
  ];
}
