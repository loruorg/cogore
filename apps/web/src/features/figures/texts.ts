import type { FigureKind } from "@cogore/figures";
import { FIGURE_WORDS, SET_WORDS } from "@cogore/figures/words";
import type { MessageKey } from "@cogore/i18n";
import type { Translate } from "../../lib/i18n";
import type { FigureTexts } from "./build";

/** The card words of a figure kind, from its `figures.<kind>.*` keys. */
export function figureTexts(kind: FigureKind, t: Translate): FigureTexts {
  const key = (part: string) => `figures.${kind}.${part}` as MessageKey;
  return {
    title: t(key("title")),
    hint: t(key("hint")),
    readout: t(key("readout")),
    alt: t(key("alt")),
    control: t(key("control")),
    words: Object.fromEntries((FIGURE_WORDS[kind] ?? []).map((word) => [word, t(key(word))])),
  };
}

/** A figure on a page: its kind, and the data set and start mode when the kind has sets. */
export interface FigureRef {
  kind: FigureKind;
  set?: string;
  mode?: number;
}

/**
 * The card words of one data set: title, hint, readout, alt and mode words from
 * `figures.<kind>.<set>.*`; the control name and shared words from the kind.
 */
export function setTexts(kind: FigureKind, set: string, t: Translate): FigureTexts {
  const own = (part: string) => `figures.${kind}.${set}.${part}` as MessageKey;
  const base = figureTexts(kind, t);
  return {
    title: t(own("title")),
    hint: t(own("hint")),
    readout: t(own("readout")),
    alt: t(own("alt")),
    control: base.control,
    words: {
      ...base.words,
      ...Object.fromEntries((SET_WORDS[kind]?.[set] ?? []).map((word) => [word, t(own(word))])),
    },
  };
}

/** The words of a figure reference: its set words, or the words of its kind. */
export function refTexts(ref: FigureRef, t: Translate): FigureTexts {
  return ref.set ? setTexts(ref.kind, ref.set, t) : figureTexts(ref.kind, t);
}

/** The page data a reference gives the build: `"set"` or `"set:mode"`. */
export function refData(ref: FigureRef): string | undefined {
  if (!ref.set) return undefined;
  return ref.mode === undefined ? ref.set : `${ref.set}:${ref.mode}`;
}

/** Level types that ask for a number, a pick or an order: a live readout could give the answer. */
export const QUIET_TYPES: ReadonlySet<string> = new Set(["estimate", "choose", "order"]);

/** The card words of a level's figure: no readout on Estimate, Choose and Order levels. */
export function briefTexts(kind: FigureKind, type: string, t: Translate): FigureTexts {
  const texts = figureTexts(kind, t);
  return QUIET_TYPES.has(type) ? { ...texts, readout: "" } : texts;
}
