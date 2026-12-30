import type { Card } from "@cogore/study";
import { type Part, splitGaps } from "@cogore/study/review";
import { studyHtml } from "../study/markup";
import type { CardText } from "./content";

/** True when the position is inside `$...$`: the gap is then a part of a formula. */
const inMath = (source: string, at: number) =>
  (source.slice(0, at).replaceAll("\\$", "").match(/\$/gu)?.length ?? 0) % 2 === 1;

/** One review card for each hidden part: the other parts show, so each one asks one thing. */
export function cardTexts(
  lesson: string,
  card: Card,
): (CardText & Required<Pick<CardText, "source">>)[] {
  const note = `${lesson}/${card.id}`;
  if (card.kind === "basic")
    return [
      {
        key: `lesson:${note}`,
        note,
        front: studyHtml(card.front),
        back: studyHtml(card.back),
        source: { front: card.front, back: card.back },
      },
    ];
  const parts = splitGaps(card.front);
  const gaps = parts.filter((part) => part.hidden);
  const side = (asked: Part, shown: boolean) => {
    // Private use characters hold the marks, so the text goes through Markdown as it is.
    const source = parts
      .map((part) => {
        if (part !== asked) return part.text;
        if (inMath(card.front, part.at))
          return shown ? `\\boxed{${part.text}}` : "\\boxed{\\;?\\;}";
        return shown ? `\uE002${part.text}\uE003` : "\uE004";
      })
      .join("");
    return studyHtml(source)
      .replaceAll("\uE002", "<mark>")
      .replaceAll("\uE003", "</mark>")
      .replaceAll("\uE004", '<span class="review-gap"><span class="sr-only">blank</span></span>');
  };
  return gaps.map((asked, index) => ({
    key: `lesson:${note}${index ? `.${index + 1}` : ""}`,
    note,
    ...(!inMath(card.front, asked.at) && /^[\p{L}\p{N} .,%+-]{1,36}$/u.test(asked.text)
      ? { gap: asked.text }
      : {}),
    source: {
      front: parts
        .map((part) => (part === asked ? (inMath(card.front, part.at) ? "?" : "[…]") : part.text))
        .join(""),
      back: parts.map((part) => part.text).join(""),
      ...(card.note ? { why: card.note } : {}),
    },
    front: side(asked, false),
    back: side(asked, true) + (card.note ? studyHtml(card.note) : ""),
  }));
}
