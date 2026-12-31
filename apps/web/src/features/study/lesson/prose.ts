import { studyHtml } from "../markup";

/**
 * Build only. The text of a lesson as HTML, with two more things for the reader: a table column
 * of numbers lines up at its right edge, and a block of code scrolls inside a fixed frame.
 */
const cell = /<(t[hd])((?: [^>]*)?)>([\s\S]*?)<\/\1>/gu;
const plain = (html: string) =>
  html
    .replace(/<[^>]+>/gu, "")
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replace(/[\u2061-\u2064\u200b]/gu, "")
    .trim();
/** One number: at most a sign or a currency before it and one unit after it. */
const amount =
  /^(?:about |up to )?(?:USD |[$~<>≤≥±+−-])?\d[\d.,⋅·×]*(?: ?(?:%|[\p{L}°µ]{1,10}(?:\/[\p{L}]{1,10})?))?$/u;
const empty = /^(?:|-|none)$/iu;

function lineUp(table: string): string {
  const rows = [...table.matchAll(/<tr>([\s\S]*?)<\/tr>/gu)].map(([, row = ""]) =>
    [...row.matchAll(cell)].map(([, , , text = ""]) => plain(text)),
  );
  const [head = [], ...body] = rows;
  const numeric = head.map((_, column) => {
    const texts = body.map((row) => row[column] ?? "");
    const filled = texts.filter((text) => !empty.test(text));
    return filled.length * 2 > texts.length && filled.every((text) => amount.test(text));
  });
  return table.replace(/<tr>[\s\S]*?<\/tr>/gu, (row) => {
    let column = 0;
    return row.replace(cell, (whole, tag: string, attributes: string, text: string) =>
      numeric[column++] && !attributes.includes("data-side")
        ? `<${tag}${attributes} data-side="end">${text}</${tag}>`
        : whole,
    );
  });
}

export const lessonHtml = (source: string): string =>
  studyHtml(source)
    .replace(/<table>[\s\S]*?<\/table>/gu, lineUp)
    .replace(/<pre [\s\S]*?<\/pre>/gu, (block) => `<div class="study-code-box">${block}</div>`);
