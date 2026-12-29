import { readCards, writeCards } from "../review/text.ts";
import {
  answerOf,
  ExchangeError,
  fileLimit,
  include,
  limit,
  maxCards,
  type Note,
  plain,
  preview,
  tagsOf,
  valid,
} from "./cards.ts";

export type TextFormat = "quizlet" | "csv" | "markdown" | "anki" | "text";
export interface Separators {
  field: string;
  row: string;
}
const tab: Separators = { field: "\t", row: "\n" };

function quizlet(text: string) {
  return text
    .replace(/\$\$?([^$]+)\$\$?/gu, (_, tex: string) =>
      tex
        .replace(/\\frac\{([^{}]+)\}\{([^{}]+)\}/gu, "($1)/($2)")
        .replace(/\\(?:cdot|times)\b/gu, "×")
        .replace(/\\(?:text|mathrm|mathbf)\{([^{}]+)\}/gu, "$1")
        .replace(/\\([a-z]+)/giu, "$1"),
    )
    .replace(/[`*]{2,}|`/gu, "")
    .replace(/\s+/gu, " ")
    .trim();
}
const quote = (value: string) =>
  `"${value.replace(/^(?=[=+@\-\t\r]|')/u, "'").replaceAll('"', '""')}"`;
const cell = (value: string) =>
  value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll("|", "&#124;")
    .replaceAll("\n", "<br>");
export function writeText(notes: readonly Note[], format: Exclude<TextFormat, "anki">) {
  if (format === "text")
    return writeCards(notes.map((n) => ({ front: n.front, back: answerOf(n) })));
  const lines = notes.map((note) => {
    const fields = [note.front, answerOf(note), note.tags.join(" ")];
    if (format === "csv") return fields.map(quote).join(",");
    if (format === "markdown") return `| ${fields.map(cell).join(" | ")} |`;
    return fields.slice(0, 2).map(quizlet).join("\t");
  });
  if (format === "markdown") lines.unshift("| Front | Back | Tags |", "| --- | --- | --- |");
  if (format === "csv") lines.unshift("Front,Back,Tags");
  return lines.join(format === "csv" ? "\r\n" : "\n");
}

/** CSV and Anki both allow quoted fields that span multiple lines. */
function* delimited(text: string, sep: string) {
  let row: string[] = [],
    value = "",
    quoted = false;
  for (let i = 0; i <= text.length; i++) {
    const ch = text[i];
    if (quoted) {
      if (ch === '"') {
        if (text[i + 1] === '"') {
          value += '"';
          i++;
        } else quoted = false;
      } else if (ch === undefined) throw new ExchangeError("invalid");
      else value += ch;
    } else if (ch === '"' && !value) quoted = true;
    else if (ch === sep || ch === "\n" || ch === undefined) {
      limit(row.length >= 256);
      row.push(value);
      value = "";
      if (ch !== sep) {
        if (row.some((v) => v.trim())) yield row;
        row = [];
      }
    } else value += ch;
    limit(value.length > 65536);
  }
}

export function readText(input: string, format: TextFormat, separators: Separators = tab) {
  limit(input.length > fileLimit || new TextEncoder().encode(input).length > fileLimit);
  const text = input.replace(/^\uFEFF/u, "").replace(/\r\n?/gu, "\n");
  valid(!text.includes("\u0000"));
  const result = preview();
  const add = (fields: string[], tags = "", html = false, guid?: string) => {
    const clean = (s: string) => (html ? plain(s, () => result.omitted++) : s);
    include(result, {
      front: clean(fields[0] ?? ""),
      back: fields.slice(1).map(clean).filter(Boolean).join("\n"),
      tags: tagsOf(tags),
      images: [],
      ...(guid ? { guid } : {}),
    });
  };
  if (format === "text") {
    const lines = text.split("\n", maxCards + 2);
    limit(lines.length > maxCards + 1 || lines.some((line) => line.length > 65536));
    const legacy = readCards(text);
    limit(legacy.cards.length + legacy.skipped.length > maxCards);
    result.skipped = legacy.skipped.length;
    for (const card of legacy.cards) add([card.front, card.back]);
  } else if (format === "quizlet") {
    const { field, row } = separators;
    if (!field || !row || field.includes(row) || row.includes(field))
      throw new ExchangeError("separators");
    const lines = text.split(row, maxCards + 2);
    limit(lines.length > maxCards + 1);
    for (const line of lines) {
      if (!line.trim()) continue;
      const index = line.indexOf(field);
      add(index < 0 ? [] : [line.slice(0, index), line.slice(index + field.length)]);
    }
  } else if (format === "markdown") {
    const lines = text.trim().split("\n", maxCards + 4);
    if (lines[1]?.includes("---")) lines.splice(0, 2);
    limit(lines.length > maxCards || lines.some((line) => line.length > 65536));
    for (const line of lines) {
      if (!line.trim()) continue;
      const fields = line
        .trim()
        .replace(/^\||\|$/gu, "")
        .replaceAll("\\|", "&#124;")
        .split("|", 4)
        .map((s) => plain(s.trim()));
      add(fields.slice(0, 2), fields[2]);
    }
  } else {
    const headers = new Map<string, string>();
    let offset = 0;
    if (format === "anki") {
      for (const line of text.split("\n", 32)) {
        if (!line.startsWith("#")) break;
        const colon = line.indexOf(":");
        if (colon > 0)
          headers.set(line.slice(1, colon).trim().toLowerCase(), line.slice(colon + 1).trim());
        offset += line.length + 1;
      }
    }
    const delimiter = headers.get("separator")?.toLowerCase();
    const names = new Map(
      Object.entries({ tab: "\t", comma: ",", semicolon: ";", space: " ", pipe: "|", colon: ":" }),
    );
    const sep = delimiter ? (names.get(delimiter) ?? delimiter) : format === "csv" ? "," : "\t";
    valid(sep.length === 1);
    const column = (name: string) => Number(headers.get(`${name} column`)) - 1;
    const meta = new Set(["guid", "notetype", "deck", "tags"].map(column));
    let first = true;
    for (const row of delimited(text.slice(offset), sep)) {
      const csv = format === "csv";
      if (
        first &&
        /^(front|term|question)$/iu.test(row[0] ?? "") &&
        /^(back|definition|answer)$/iu.test(row[1] ?? "")
      ) {
        first = false;
        continue;
      }
      first = false;
      const fields = csv
        ? row.map((s) => s.replace(/^'(?=[=+@\-\t\r'])/u, ""))
        : row.filter((_, i) => !meta.has(i));
      const tags = csv
        ? fields[2]
        : (row[column("tags")] ?? (fields.length === 3 ? fields[2] : ""));
      add(
        csv || (!Number.isFinite(column("tags")) && fields.length === 3)
          ? fields.slice(0, 2)
          : fields,
        tags,
        !csv && headers.get("html") !== "false",
        row[column("guid")],
      );
    }
  }
  return result;
}
