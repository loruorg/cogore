import type { Schedule } from "../review/schedule.ts";
import { type OwnCard, ownLimit, ownProblem } from "../review/text.ts";

export const MiB = 1024 * 1024;
export const fileLimit = 32 * MiB;
export const maxCards = 10_000;
export const imageLimit = MiB;
export const imageTotal = 12 * MiB;
export type Side = "front" | "back";
export interface Picture {
  side: Side;
  type: "png" | "jpeg" | "gif" | "webp";
  base64: string;
}
export interface Imported extends OwnCard {
  tags: string[];
  images: Picture[];
  guid?: string;
  schedule?: Schedule;
}
export interface Note extends OwnCard {
  key: string;
  deck: string[];
  tags: string[];
  images?: Picture[];
  why?: string;
  lesson?: string;
}
export interface Preview {
  cards: Imported[];
  skipped: number;
  omitted: number;
}
export class ExchangeError extends Error {
  constructor(
    code: "large" | "invalid" | "empty" | "separators" | "connection" | "denied" | "locked",
  ) {
    super(code);
    this.code = code;
  }
  readonly code;
}
export function limit(tooLarge: boolean) {
  if (tooLarge) throw new ExchangeError("large");
}
export function valid(ok: unknown): asserts ok {
  if (!ok) throw new ExchangeError("invalid");
}
export function preview(): Preview {
  return { cards: [], skipped: 0, omitted: 0 };
}
export function include(result: Preview, card: Imported) {
  limit(result.cards.length + result.skipped >= maxCards);
  card.front = card.front.trim();
  card.back = card.back.trim();
  for (const side of ["front", "back"] as const) {
    if (!card[side] && card.images.some((image) => image.side === side)) card[side] = "[…]";
  }
  if (card.front.length > ownLimit || card.back.length > ownLimit || ownProblem(card))
    result.skipped++;
  else result.cards.push(card);
}
export function tagsOf(text: string) {
  return Array.from(new Set(text.split(/\s+/u).filter(Boolean)));
}

const entities = new Map(
  Object.entries({ amp: "&", lt: "<", gt: ">", nbsp: " ", quot: '"', apos: "'" }),
);
function decode(text: string) {
  return text.replace(
    /&(amp|lt|gt|nbsp|quot|apos|#\d{1,7}|#x[\da-f]{1,6});/giu,
    (match, name: string) => {
      const point = name.startsWith("#x")
        ? Number.parseInt(name.slice(2), 16)
        : Number(name.slice(1));
      return (
        entities.get(name) ?? (point > 0 && point <= 0x10ffff ? String.fromCodePoint(point) : match)
      );
    },
  );
}

/** Only text and names of local images leave the parser. No document is created. */
export function plain(html: string, image?: (name: string) => void) {
  return decode(
    html
      .replace(/<(script|style|iframe|object|svg)\b[^>]*>[\s\S]*?<\/\1\s*>/giu, "")
      .replace(/<img\b[^>]*>/giu, (tag) => {
        const attr = /\ssrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/iu.exec(tag);
        image?.(decode(attr?.[1] ?? attr?.[2] ?? attr?.[3] ?? ""));
        return "";
      })
      .replace(/<(?:br\b[^>]*|\/(?:p|div|li|tr|pre))>/giu, "\n")
      .replace(/<\/?[a-z!][^>]*>/giu, "")
      .replace(/\[sound:[^\]]+\]/giu, ""),
  )
    .replace(/\{\{c\d+::([^{}]*?)(?:::[^{}]*)?\}\}/gu, "{{$1}}")
    .replace(/\\\((.*?)\\\)/gu, (_, tex: string) => `$${tex}$`)
    .replace(/\\\[([\s\S]*?)\\\]/gu, (_, tex: string) => `$$${tex}$$`)
    .trim();
}

export const answerOf = (note: Note) =>
  [note.back, note.why, note.lesson && `https://cogore.com/lessons/${note.lesson}`]
    .filter(Boolean)
    .join("\n");
