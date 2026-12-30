import type { MessageKey } from "@cogore/i18n";
import type { Lesson } from "@cogore/study";
import { readLevelMap } from "../../../lib/map-content";
import { problemPath } from "../../code/problem";
import { readProblems } from "../../code/problems";
import { labTopic } from "../../labs/topics";
import { conceptTitles } from "../../read/learn-data";
import { toolPath, tools } from "../../tools/tools";
import { studyContent } from "../content";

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

/** The most labs that a lesson borrows from its neighbours. */
const MOST_LABS = 2;

/**
 * The calculators that use the math of a lesson. A lesson with no lab of its own also gets
 * the labs of the lessons that it needs, then of the lessons that need it.
 */
export function nearbyLinks(lesson: Pick<Lesson, "id" | "requires" | "sections">): RelatedLink[] {
  const { lessons, lesson: byId } = studyContent();
  const labsOf = (sections: Lesson["sections"]) => sections.flatMap(({ lab }) => lab ?? []);
  const near = labsOf(lesson.sections).length
    ? []
    : [
        ...lesson.requires.flatMap((id) => byId.get(id) ?? []),
        ...lessons.filter(({ requires }) => requires.includes(lesson.id)),
      ].flatMap(({ sections }) => labsOf(sections));
  return [
    ...[...new Set(near)].slice(0, MOST_LABS).map((id) => ({
      title: labTopic(id),
      href: `/labs/${id}`,
      kind: "study.kind.lab" as const,
    })),
    ...tools
      .filter((tool) => tool.lessons.includes(lesson.id))
      .map((tool) => ({
        title: tool.title,
        href: toolPath(tool),
        kind: "study.kind.tool" as const,
      })),
  ];
}
