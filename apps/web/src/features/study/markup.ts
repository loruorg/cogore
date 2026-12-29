import katex from "katex";
import { tidyMath } from "./mathml";

/**
 * Build only. The text of the study content (packages/study) as HTML: paragraphs, lists,
 * tables, fenced code, `code`, **bold** and TeX math in `$...$` or `$$...$$`. Math becomes
 * MathML, so a page ships no math script and no math style sheet. Everything else is escaped.
 */
const escapeHtml = (value: string) =>
  value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");

/** One formula as a `<math>` element. A TeX error stops the build and names the formula. */
export function mathHtml(tex: string, display = false): string {
  const html = katex.renderToString(tex.trim(), {
    output: "mathml",
    displayMode: display,
    throwOnError: true,
    strict: "ignore",
    trust: false,
  });
  const math = html.match(/<math[\s\S]*<\/math>/u)?.[0];
  if (!math) throw new Error(`KaTeX gave no MathML for: ${tex}`);
  // The TeX source repeats each formula in the page, and some screen readers read it too.
  return tidyMath(
    math
      .replace(/<annotation[\s\S]*?<\/annotation>/gu, "")
      .replace(/<semantics>([\s\S]*)<\/semantics>/u, "$1"),
    display,
  );
}

/** Code and math first: their text is never Markdown. An escaped `\$` is a dollar sign. */
const token = /(`+)([\s\S]+?)\1(?!`)|\$\$([\s\S]+?)\$\$|\$((?:\\.|[^$\\])+?)\$|\\([$*`\\|])/gu;

function emphasis(source: string): string {
  return escapeHtml(source).replace(/\*\*([^*]+(?:\*[^*]+)*)\*\*/gu, "<strong>$1</strong>");
}

/** Long code and long formulas may break, so only the last piece stays with the sign. */
function keep(html: string, end: string): string {
  const at = html.lastIndexOf("<wbr>");
  const last = html.slice(at < 0 ? 0 : at + 5);
  if (last.startsWith("<code>") && last.length > 36) return html + end;
  return `${at < 0 ? "" : html.slice(0, at + 5)}<span class="study-keep">${last}${end}</span>`;
}

/** Text of one line: a title, a choice, a table cell. */
export function studyInline(source: string): string {
  const held: string[] = [];
  // A private use character holds the place of each finished part, so bold can go around it.
  const hold = (html: string) => `\uE000${held.push(html) - 1}\uE001`;
  const text = source
    .replace(/[\uE000\uE001]/gu, "")
    .replace(token, (_whole, _ticks, code, block, math, literal) => {
      if (code !== undefined) return hold(`<code>${escapeHtml(code.trim())}</code>`);
      if (block !== undefined) return hold(mathHtml(block, true));
      if (math !== undefined) return hold(mathHtml(math));
      return hold(escapeHtml(literal));
    });
  // A formula and the comma or full stop after it stay on one line.
  return emphasis(text)
    .replace(/\uE000(\d+)\uE001([.,:;?!)]+)/gu, (_whole, index: string, end: string) =>
      keep(held[Number(index)] ?? "", end),
    )
    .replace(/\uE000(\d+)\uE001/gu, (_whole, index: string) => held[Number(index)] ?? "");
}

/** The text with no markup, for attributes, search and descriptions. */
export function studyPlain(source: string): string {
  return source
    .replace(/\$\$?([^$]+)\$\$?/gu, (_whole, tex: string) =>
      tex
        .replace(/\\(?:text|mathrm|mathbf|operatorname)\{([^{}]*)\}/gu, "$1")
        .replace(/\\([a-zA-Z]+)/gu, "$1")
        .replace(/[{}\\]/gu, ""),
    )
    .replace(/`([^`]+)`/gu, "$1")
    .replace(/\*\*([^*]+)\*\*/gu, "$1")
    .replace(/\s+/gu, " ")
    .trim();
}

const itemStart = /^(\s*)(?:([-*+])|(\d+)[.)])\s+(.*)$/u;
/** "ul", "ol" or nothing: a new kind of marker at the same depth starts a new list. */
const listKind = (line: string) => {
  const start = line.match(itemStart);
  return start ? (start[2] ? "ul" : "ol") : undefined;
};
const tableRule = /^\s*\|?\s*:?-+:?\s*(?:\|\s*:?-+:?\s*)*\|?\s*$/u;

function cells(line: string): string[] {
  const out: string[] = [""];
  // A bar inside code, inside math or after a backslash does not end the cell.
  for (const part of line.trim().match(/`[^`]*`|\$[^$]*\$|\\.|[^`$\\]|[`$\\]/gu) ?? []) {
    if (part === "|") out.push("");
    else out[out.length - 1] += part;
  }
  if (out[0]?.trim() === "") out.shift();
  if (out.at(-1)?.trim() === "") out.pop();
  return out.map((cell) => cell.trim());
}

function tableHtml(rows: readonly string[]): string {
  const [head = "", rule = "", ...body] = rows;
  const sides = cells(rule).map((cell) =>
    cell.endsWith(":") ? (cell.startsWith(":") ? "center" : "end") : "",
  );
  const side = (index: number) => (sides[index] ? ` data-side="${sides[index]}"` : "");
  const heads = cells(head);
  const row = (line: string) =>
    `<tr>${cells(line)
      .map((cell, index) => `<td${side(index)}>${studyInline(cell)}</td>`)
      .join("")}</tr>`;
  return (
    `<div class="study-table" tabindex="0" role="group"><table><thead><tr>${heads
      .map((cell, index) => `<th scope="col"${side(index)}>${studyInline(cell)}</th>`)
      .join("")}</tr></thead>` + `<tbody>${body.map(row).join("")}</tbody></table></div>`
  );
}

interface ListItem {
  text: string[];
  children: string[];
}

/** A list and the deeper lists inside its items. */
function listHtml(lines: readonly string[]): string {
  const first = lines[0]?.match(itemStart);
  if (!first) return "";
  const depth = first[1]?.length ?? 0;
  const ordered = first[3] !== undefined;
  const items: ListItem[] = [];
  for (const line of lines) {
    const start = line.match(itemStart);
    const item = items.at(-1);
    if (start && (start[1]?.length ?? 0) <= depth)
      items.push({ text: [start[4] ?? ""], children: [] });
    else if (start || item?.children.length) item?.children.push(line);
    else item?.text.push(line.trim());
  }
  const tag = ordered ? "ol" : "ul";
  const from = ordered && first[3] !== "1" ? ` start="${first[3]}"` : "";
  return `<${tag}${from}>${items
    .map((item) => `<li>${studyInline(item.text.join(" "))}${listHtml(item.children)}</li>`)
    .join("")}</${tag}>`;
}

/** Blocks of text: a section, a solution, a brief. */
export function studyHtml(source: string): string {
  const lines = source.replace(/\r\n?/gu, "\n").split("\n");
  const html: string[] = [];
  let paragraph: string[] = [];
  const flush = () => {
    if (paragraph.length) html.push(`<p>${studyInline(paragraph.join(" "))}</p>`);
    paragraph = [];
  };
  const display = (tex: string) =>
    html.push(`<div class="study-math" tabindex="0" role="group">${mathHtml(tex, true)}</div>`);
  for (let index = 0; index < lines.length; index++) {
    const line = lines[index] ?? "";
    const fence = line.match(/^\s*(```|~~~)/u)?.[1];
    if (fence) {
      flush();
      const code: string[] = [];
      while (++index < lines.length && !lines[index]?.trim().startsWith(fence))
        code.push(lines[index] ?? "");
      html.push(`<pre tabindex="0"><code>${escapeHtml(code.join("\n"))}</code></pre>`);
    } else if (line.trim().startsWith("$$")) {
      flush();
      const first = line.trim().slice(2);
      const parts = [first];
      while (!parts.at(-1)?.includes("$$") && ++index < lines.length)
        parts.push(lines[index] ?? "");
      const whole = parts.join("\n");
      const end = whole.indexOf("$$");
      if (end < 0) throw new Error(`Display math has no end: ${first}`);
      display(whole.slice(0, end));
      const rest = whole.slice(end + 2).trim();
      if (rest) paragraph.push(rest);
    } else if (line.includes("|") && tableRule.test(lines[index + 1] ?? "") && line.trim()) {
      flush();
      const rows = [line];
      while (lines[index + 1]?.includes("|")) rows.push(lines[++index] ?? "");
      html.push(tableHtml(rows));
    } else if (itemStart.test(line)) {
      flush();
      const rows = [line];
      for (; index + 1 < lines.length; index++) {
        const next = lines[index + 1] ?? "";
        const goesOn = listKind(next) === listKind(line) || /^\s+\S/u.test(next);
        // One empty line between two items keeps the list together.
        const gap = !next.trim() && listKind(lines[index + 2] ?? "") === listKind(line);
        if (!goesOn && !gap) break;
        if (!gap) rows.push(next);
      }
      html.push(listHtml(rows));
    } else if (!line.trim()) flush();
    else {
      const heading = line.match(/^#{1,6}\s+(.+?)\s*#*\s*$/u)?.[1];
      if (heading) {
        flush();
        html.push(`<h4>${studyInline(heading)}</h4>`);
      } else paragraph.push(line.trim());
    }
  }
  flush();
  return html.join("\n");
}
