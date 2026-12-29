/**
 * Build only. Makes the MathML of KaTeX look right in browsers, which follow MathML Core:
 * - They draw no `mathvariant`, so bold, script and double-struck letters become the letters
 *   of Unicode that have this shape.
 * - TeX sets no space around `+`, `=` and `,` in a subscript, and a thin space after `ln`.
 */
interface Node {
  tag: string;
  attributes: string;
  children: (Node | string)[];
}

const starts: Record<string, readonly [upper: number, lower: number, digit?: number]> = {
  bold: [0x1d400, 0x1d41a, 0x1d7ce],
  "bold-italic": [0x1d468, 0x1d482],
  script: [0x1d49c, 0x1d4b6],
  "double-struck": [0x1d538, 0x1d552, 0x1d7d8],
  fraktur: [0x1d504, 0x1d51e],
  "sans-serif": [0x1d5a0, 0x1d5ba, 0x1d7e2],
  monospace: [0x1d670, 0x1d68a, 0x1d7f6],
};
/** Letters that Unicode had before it made these blocks. */
const older: Record<string, Record<string, string>> = {
  script: {
    B: "ℬ",
    E: "ℰ",
    F: "ℱ",
    H: "ℋ",
    I: "ℐ",
    L: "ℒ",
    M: "ℳ",
    R: "ℛ",
    e: "ℯ",
    g: "ℊ",
    o: "ℴ",
  },
  "double-struck": { C: "ℂ", H: "ℍ", N: "ℕ", P: "ℙ", Q: "ℚ", R: "ℝ", Z: "ℤ" },
  fraktur: { C: "ℭ", H: "ℌ", I: "ℑ", R: "ℜ", Z: "ℨ" },
};
const greek: Record<string, readonly [upper: number, lower: number]> = {
  bold: [0x1d6a8, 0x1d6c2],
  "bold-italic": [0x1d71c, 0x1d736],
};

export function mathLetters(text: string, variant: string): string {
  const start = starts[variant];
  if (!start) return text;
  return [...text]
    .map((letter) => {
      const known = older[variant]?.[letter];
      if (known) return known;
      const code = letter.codePointAt(0) ?? 0;
      const shift = (from: number, base: number | undefined) =>
        base === undefined ? letter : String.fromCodePoint(base + code - from);
      if (/[A-Z]/u.test(letter)) return shift(65, start[0]);
      if (/[a-z]/u.test(letter)) return shift(97, start[1]);
      if (/[0-9]/u.test(letter)) return shift(48, start[2]);
      if (/[Α-Ω]/u.test(letter)) return shift(0x391, greek[variant]?.[0]);
      if (/[α-ω]/u.test(letter)) return shift(0x3b1, greek[variant]?.[1]);
      return letter;
    })
    .join("");
}

function parse(source: string): Node {
  const root: Node = { tag: "", attributes: "", children: [] };
  const stack = [root];
  for (const [part] of source.matchAll(/<[^>]+>|[^<]+/gu)) {
    const top = stack.at(-1) as Node;
    const open = part.match(/^<([a-z]+)((?:\s[^>]*?)?)(\/?)>$/u);
    if (part.startsWith("</")) stack.pop();
    else if (open) {
      const node = { tag: open[1] ?? "", attributes: open[2] ?? "", children: [] };
      top.children.push(node);
      if (!open[3]) stack.push(node);
    } else top.children.push(part);
  }
  return root;
}
const print = (node: Node | string): string =>
  typeof node === "string"
    ? node
    : `<${node.tag}${node.attributes}>${node.children.map(print).join("")}</${node.tag}>`;

const textOf = (node: Node | string | undefined): string =>
  node === undefined ? "" : typeof node === "string" ? node : node.children.map(textOf).join("");
/** The function name and its invisible "apply" sign. */
const apply = "\u2061";
const endsWithApply = (node: Node | string | undefined): boolean =>
  typeof node === "object" &&
  (node.tag === "mo"
    ? textOf(node) === apply
    : node.tag === "mrow"
      ? endsWithApply(node.children.at(-1))
      : /^m(?:sub|sup|subsup|under|over|underover)$/u.test(node.tag) &&
        endsWithApply(node.children[0]));

/** Where a node with these scripts puts small text: every child after the base. */
const scripts = /^m(?:sub|sup|subsup|under|over|underover)$/u;
const thin = (): Node => ({ tag: "mspace", attributes: ' width="0.1667em"', children: [] });

function tidy(node: Node, small: boolean) {
  if (/^m[ino]$/u.test(node.tag)) {
    const variant = node.attributes.match(/\smathvariant="([^"]+)"/u)?.[1];
    if (variant && starts[variant]) {
      node.children = [mathLetters(textOf(node), variant)];
      node.attributes = node.attributes.replace(/\smathvariant="[^"]+"/u, "");
      // One letter in `mi` turns italic by itself; the new letter has its shape already.
      if (node.tag === "mi") node.attributes += ' mathvariant="normal"';
    }
    if (node.tag === "mo" && textOf(node) !== apply) {
      if (small) node.attributes += ' lspace="0" rspace="0"';
      else if (/^[,;]$/u.test(textOf(node)) || textOf(node) === "…")
        node.attributes += ' lspace="0" rspace="0.1667em"';
    }
    return;
  }
  const list: Node["children"] = [];
  let before: Node | undefined;
  node.children.forEach((child, index) => {
    if (typeof child === "string") {
      list.push(child);
      return;
    }
    // A minus at the start, or after another sign, belongs to what follows it.
    if (
      child.tag === "mo" &&
      /^[−+±]$/u.test(textOf(child)) &&
      node.tag === "mrow" &&
      (!before || (before.tag === "mo" && !/^[)\]}|!]$/u.test(textOf(before))))
    )
      child.attributes += ' form="prefix" lspace="0" rspace="0"';
    else if (scripts.test(node.tag)) tidy(child, small || index > 0);
    else tidy(child, small);
    if (before && !small && endsWithApply(before) && !/^[([{|]/u.test(textOf(child)))
      list.push(thin());
    list.push(child);
    before = child;
  });
  node.children = list;
}

/** A long formula in a line of text, as pieces that end after a sign. MathML has no breaks. */
const breakAfter = /^[=≈≤≥<>→+×⋅−]$/u;
const longest = 16;
function pieces(math: Node): Node[] {
  const row = math.children[0];
  if (typeof row !== "object" || row.tag !== "mrow" || textOf(row).length <= longest) return [math];
  const parts: Node["children"][] = [[]];
  let length = 0;
  for (const child of row.children) {
    parts.at(-1)?.push(child);
    length += textOf(child).length;
    const sign = typeof child === "object" && child.tag === "mo" && breakAfter.test(textOf(child));
    if (sign && length >= 6 && !/form="prefix"/u.test(child.attributes)) {
      parts.push([]);
      length = 0;
    }
  }
  return parts
    .filter((children) => children.length > 0)
    .map((children) => ({ ...math, children: [{ ...row, children }] }));
}

export function tidyMath(math: string, display: boolean): string {
  const root = parse(math);
  return root.children
    .flatMap((child): (Node | string)[] => {
      if (typeof child === "string") return [child];
      tidy(child, false);
      return display ? [child] : pieces(child);
    })
    .map(print)
    .join("<wbr>");
}
