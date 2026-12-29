import { builds, type FigureKind } from "@cogore/figures";
import { cardFrom, type FigureTexts } from "./card";

export type { FigureTexts };

/**
 * Build only (server). The whole card as HTML, complete with JavaScript off. The client draws
 * a lazy card with `./draw`, which loads only the drawing code of that one kind.
 */
export function cardHtml(
  kind: FigureKind,
  texts: FigureTexts,
  locale = "en",
  foot = "",
  data?: unknown,
): string {
  return cardFrom(builds[kind], kind, texts, locale, foot, data);
}

/**
 * Build only. A figure with no card: the drawing alone, for a page that says the rest in its
 * own text (the 404 page). It still moves with the live code of its kind.
 */
export function bareHtml(kind: FigureKind, alt: string, className = "", data?: unknown): string {
  const built = builds[kind].build(alt, data);
  return (
    `<figure class="fx fx-bare${className ? ` ${className}` : ""}" data-figure="${kind}" style="--fx-ratio:${built.width}/${built.height}">` +
    `<div class="fx-stage">${built.svg}</div></figure>`
  );
}
