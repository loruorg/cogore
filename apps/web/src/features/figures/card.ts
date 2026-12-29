import type { FigureBuild, FigureKind } from "@cogore/figures";
import { fill } from "@cogore/figures/format";
import { escapeText } from "@cogore/figures/svg";

/** The words of one figure card, already translated. */
export interface FigureTexts {
  /** Short title in Trace caps. */
  title: string;
  /** One line that says how to use it. */
  hint: string;
  /** Readout template with `{placeholders}` the live code fills. Empty: no readout. */
  readout: string;
  /** What the drawing shows, for screen readers. */
  alt: string;
  /** Name of the control the stage becomes with JavaScript on. */
  control: string;
  /** Extra words the live readout needs, by name. */
  words: Record<string, string>;
}

/**
 * The whole card as HTML: the drawing, the title, the hint and the readout of the end state.
 * It is complete with JavaScript off.
 */
export function cardFrom(
  figure: FigureBuild,
  kind: FigureKind,
  texts: FigureTexts,
  locale = "en",
  foot = "",
  data?: unknown,
): string {
  const built = figure.build(texts.alt, data);
  const value = fill(texts.readout, figure.end(locale, texts.words, data));
  const e = escapeText;
  const words = Object.entries(texts.words)
    .map(([name, text]) => ` data-w-${name}="${e(text)}"`)
    .join("");
  return (
    `<figure class="fx fx-card" data-figure="${kind}" style="--fx-ratio:${built.width}/${built.height}">` +
    `<figcaption class="fx-head"><span class="fx-title">${e(texts.title)}</span>` +
    `<span class="fx-hint">${e(texts.hint)}</span></figcaption>` +
    `<div class="fx-stage" data-label="${e(texts.control)}">${built.svg}</div>` +
    `<p class="fx-readout"${texts.readout ? "" : " hidden"}><span data-fx-readout data-template="${e(texts.readout)}"${words}>${e(value)}</span></p>` +
    foot +
    "</figure>"
  );
}
