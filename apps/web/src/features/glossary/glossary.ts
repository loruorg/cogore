import source from "../../../../../packages/content/glossary/en.json";
import { readContent } from "../../lib/content";
import { studyContent } from "../study/content";

/** `packages/content/glossary/en.json`: `concepts` by concept ID, and terms with their lesson. */
const concepts: Readonly<Record<string, string | undefined>> = source.concepts;

/** The one-sentence definition of a concept whose own text starts with an example. */
export const conceptDefinition = (id: string): string | undefined => concepts[id];

export interface Entry {
  term: string;
  text: string;
  href: string;
}

const first = (text: string) => text.match(/^.*?[.?](?=\s|$)/)?.[0] ?? text;

let entries: Entry[] | undefined;
/** Build only. Every term in the order of the alphabet. An unknown lesson or concept stops the build. */
export function glossary(): Entry[] {
  if (entries) return entries;
  const { core, text } = readContent();
  const { lesson } = studyContent();
  for (const id of Object.keys(concepts))
    if (!core.concepts[id]) throw new Error(`Glossary: "${id}" is not a concept.`);
  entries = [
    ...Object.keys(core.concepts).flatMap((id) => {
      const words = text.concepts[id];
      return words
        ? [
            {
              term: words.title,
              text: concepts[id] ?? first(words.definition),
              href: `/learn/${id}`,
            },
          ]
        : [];
    }),
    ...source.terms.map(({ term, text: definition, lesson: id }) => {
      if (!lesson.has(id)) throw new Error(`Glossary: "${term}" names no lesson: ${id}.`);
      return { term, text: definition, href: `/lessons/${id}` };
    }),
  ].sort((a, b) => a.term.localeCompare(b.term, "en"));
  return entries;
}

/** The ID of a term on the page: `kv-cache`. */
export const termId = (term: string): string =>
  term
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
