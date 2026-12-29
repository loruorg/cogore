/**
 * Own cards as text. One card per line: front, a tab, back. A line with a `{{hidden part}}`
 * needs no back. `\n` is a line break, `\t` a tab and `\\` a backslash. Lines that start
 * with `#` are notes. The format opens in a spreadsheet and imports from one.
 */
export interface OwnCard {
  front: string;
  /** Empty for a card with a hidden part. */
  back: string;
}
export interface Part {
  text: string;
  hidden: boolean;
  /** The position of the text in the source. */
  at: number;
}
/** Splits text at each `{{hidden part}}`. Braces inside a part (`{{$e^{x}$}}`) stay in it. */
export function splitGaps(source: string): Part[] {
  const parts: Part[] = [];
  let from = 0;
  const add = (start: number, end: number, hidden: boolean) => {
    if (end > start) parts.push({ text: source.slice(start, end), hidden, at: start });
  };
  for (let open = source.indexOf("{{"); open >= 0; open = source.indexOf("{{", open)) {
    let depth = 0;
    let end = open + 2;
    for (; end < source.length; end++) {
      if (source[end] === "{") depth++;
      else if (source[end] === "}" && depth) depth--;
      else if (source.startsWith("}}", end)) break;
    }
    if (end >= source.length || !source.slice(open + 2, end).trim()) {
      open += 2;
      continue;
    }
    add(from, open, false);
    add(open + 2, end, true);
    from = open = end + 2;
  }
  add(from, source.length, false);
  return parts;
}
export const isCloze = (front: string) => splitGaps(front).some((part) => part.hidden);
/** The longest side of an own card, in characters. */
export const ownLimit = 2000;

/** Why a card cannot be saved, or null. */
export function ownProblem({ front, back }: OwnCard): "front" | "back" | "long" | null {
  if (!front.trim()) return "front";
  if (!back.trim() && !isCloze(front)) return "back";
  return front.length > ownLimit || back.length > ownLimit ? "long" : null;
}

const pack = (value: string) =>
  value
    .replace(/\r\n?/gu, "\n")
    .replaceAll("\\", "\\\\")
    .replaceAll("\t", "\\t")
    .replaceAll("\n", "\\n");
const unpack = (value: string) =>
  value.replace(/\\([nt\\])/gu, (_, mark: string) =>
    mark === "n" ? "\n" : mark === "t" ? "\t" : "\\",
  );

export function writeCards(cards: readonly OwnCard[]): string {
  return cards
    .map(({ front, back }) => {
      const line = [front, back].map((side) => pack(side.trim())).join("\t");
      // A front that starts with # would read back as a note.
      return line.startsWith("#") ? ` ${line}` : line;
    })
    .map((line) => `${line}\n`)
    .join("");
}
/** Reads cards. `skipped` has the line numbers with no usable card. */
export function readCards(text: string): { cards: OwnCard[]; skipped: number[] } {
  const cards: OwnCard[] = [];
  const skipped: number[] = [];
  text
    .replace(/^\uFEFF/u, "")
    .split(/\r?\n/u)
    .forEach((line, index) => {
      if (!line.trim() || line.startsWith("#")) return;
      const [front = "", ...rest] = line.split("\t");
      const card = {
        front: unpack(front).trim(),
        back: unpack(rest.join(" ")).trim(),
      };
      if (ownProblem(card)) skipped.push(index + 1);
      else cards.push(card);
    });
  return { cards, skipped };
}
