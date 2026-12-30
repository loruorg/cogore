import { createHash } from "node:crypto";
import type { Note } from "@cogore/study/exchange";
import { buildPackage } from "@cogore/study/exchange/build";
import { buildMark } from "../../lib/features";
import { studyContent } from "../study/content";
import { site } from "../study/seo";
import { cardTexts } from "./cloze";

/**
 * Build only: one Anki package per course, `/decks/{course}.apkg`, and their list, `/decks.json`.
 * The keys are those of the cards that a learner sends from the review page, so Anki updates
 * a card in place of adding it twice. The add-on reads the field names of the list.
 */
export interface Deck {
  id: string;
  title: string;
  summary: string;
  notes: Note[];
}

let decks: Deck[] | undefined;
export function courseDecks(): Deck[] {
  decks ??= studyContent()
    .courses.map(({ id, title, summary, modules }) => {
      const ids = modules.flatMap(({ steps }) =>
        steps.filter((step) => step.kind === "lesson").map((step) => step.id),
      );
      const notes = [...new Set(ids)].flatMap((lessonId) => {
        const lesson = studyContent().lesson.get(lessonId);
        return (lesson?.cards ?? []).flatMap((card) =>
          cardTexts(lessonId, card).map(
            ({ key, source }): Note => ({
              key,
              lesson: lessonId,
              deck: ["Cogore", title, lesson?.title ?? lessonId],
              tags: [lesson?.track ?? id, lessonId, id],
              ...source,
            }),
          ),
        );
      });
      return { id, title, summary, notes };
    })
    .filter((deck) => deck.notes.length);
  return decks;
}

export const deckList = () =>
  courseDecks().map(({ id, title, summary, notes }) => ({
    id,
    title,
    summary,
    cards: notes.length,
    url: `${site}/courses/${id}`,
    file: `${site}/decks/${id}.apkg`,
    /** Changes when a card of the deck changes. */
    version: createHash("sha256").update(JSON.stringify(notes)).digest("hex").slice(0, 16),
  }));

/** Anki replaces a card only when the package is newer, so the time is the release day. */
export const deckFile = (deck: Deck) =>
  buildPackage(
    deck.notes,
    buildMark.date ? Date.parse(buildMark.date.replaceAll(".", "-")) : Date.now(),
  );
