/**
 * An explainer: one motion graphic beside one section of a lesson. It shows the numbers and the
 * words of that section, so the picture adds no fact. Rules for the author:
 *
 * - `art` is the body of an SVG with a view box of 480 by `height`. Without motion it shows the
 *   end of the story: every style outside `[data-live]` draws that still.
 * - `css` holds the moving parts, nested in `.explain-{id}[data-live]`. Each animation lasts
 *   `var(--loop)`, runs `infinite` and starts at 0, so the whole graphic is one clock that the
 *   learner can scrub. Delays belong into the keyframe percentages.
 * - The last 4 percent of the loop fade out (kit). Hold the result before that for 1.5 s or more.
 * - A number that counts is `<text data-keys="0:0 0.6:570 1:570">`: progress and value.
 * - Colors come from the classes of explain.css. State colors only for state, with a glyph.
 */
export interface Explainer {
  /** The file name. */
  id: string;
  /** The ID of the lesson and the title of the section that the graphic explains. */
  lesson: string;
  section: string;
  /** Paragraphs of the section before the graphic. All of them without this field. */
  after?: number;
  height: number;
  /** The length of the loop in seconds, at most 8. */
  seconds: number;
  art: string;
  css: string;
}

const known = import.meta.glob<{ default: Explainer }>("./art/*.ts", {
  eager: true,
});

export const explainers: readonly Explainer[] = Object.values(known).map((file) => file.default);

export function explainerFor(lesson: string, section: string): Explainer | undefined {
  return explainers.find((item) => item.lesson === lesson && item.section === section);
}
