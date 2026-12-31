import type { Code } from "@cogore/study";

/**
 * Build only. Code in black and white: words of the language are heavy, text for people is quiet.
 * The text stays the same to the character, so a copy of the block runs.
 */
type Kind = "note" | "text" | "word" | "name" | "number";
interface Token {
  kind?: Kind;
  text: string;
}

const words = (list: string) => new Set(list.split(" "));
type Lang = Exclude<Code["lang"], "text">;
const rules: Record<Lang, { comment: string; text: string; words: Set<string> }> = {
  python: {
    comment: "#[^\\n]*",
    text: `[rbfuRBFU]{0,2}(?:"""[\\s\\S]*?"""|'''[\\s\\S]*?'''|"(?:\\\\.|[^"\\\\\\n])*"|'(?:\\\\.|[^'\\\\\\n])*')`,
    words: words(
      "False None True and as assert async await break case class continue def del elif else except finally for from global if import in is lambda match nonlocal not or pass raise return try while with yield",
    ),
  },
  bash: {
    // A "#" inside a word or after "$" is not a comment.
    comment: "(?<=^|\\s)#[^\\n]*",
    text: `"(?:\\\\.|[^"\\\\])*"|'[^']*'`,
    words: words(
      "case cd do done echo elif else esac exit export fi for function if in local return set then until while",
    ),
  },
  cpp: {
    comment: "//[^\\n]*|/\\*[\\s\\S]*?\\*/",
    text: `"(?:\\\\.|[^"\\\\\\n])*"|'(?:\\\\.|[^'\\\\\\n])*'|(?<=#include )<[^>\\n]+>`,
    words: words(
      "#include #define #pragma auto bool break char class const constexpr continue double else enum extern false float for if inline int long namespace nullptr return short sizeof size_t static struct switch template true typedef typename uint32_t uint64_t unsigned using void while __device__ __global__ __host__ __shared__",
    ),
  },
  yaml: {
    comment: "(?<=^|\\s)#[^\\n]*",
    text: `"(?:\\\\.|[^"\\\\])*"|'[^']*'`,
    words: words("false null true"),
  },
  sql: {
    comment: "--[^\\n]*",
    text: "'(?:''|[^'])*'",
    words: words(
      "ALL AND AS ASC BEGIN BETWEEN BY CASE COMMIT CONFLICT CREATE DELETE DESC DISTINCT DO ELSE END EXISTS FOR FROM GROUP HAVING IN INDEX INNER INSERT INTERVAL INTO IS JOIN KEY LEFT LIKE LIMIT NOT NOTHING NULL ON OR ORDER OVER PARTITION PRIMARY REFERENCES RETURNING ROW_NUMBER SELECT SET TABLE THEN UNION UNIQUE UPDATE USING VALUES WHEN WHERE WITH",
    ),
  },
};
const number =
  "(?<![\\w.])(?:0[xX][\\da-fA-F_]+|(?:\\d[\\d_]*\\.?[\\d_]*|\\.\\d[\\d_]*)(?:[eE][-+]?\\d+)?)";
const definition = words("def class struct");

export function tokens(text: string, lang: Code["lang"]): Token[] {
  if (lang === "text") return [{ text }];
  const rule = rules[lang];
  const pattern = new RegExp(
    `(?<note>${rule.comment})|(?<text>${rule.text})|(?<number>${number})|(?<word>#?[\\p{L}_][\\p{L}\\p{N}_]*)`,
    "gu",
  );
  const out: Token[] = [];
  const push = (part: string, kind?: Kind) => {
    const last = out.at(-1);
    if (last && last.kind === kind) last.text += part;
    else if (part) out.push(kind ? { kind, text: part } : { text: part });
  };
  let end = 0;
  let before = "";
  for (const match of text.matchAll(pattern)) {
    push(text.slice(end, match.index));
    const [part] = match;
    const { note, text: quoted, number: value, word } = match.groups ?? {};
    const known = lang === "sql" ? part.toUpperCase() : part;
    if (note) push(part, "note");
    else if (quoted) push(part, "text");
    else if (value) push(part, "number");
    else if (word && rule.words.has(known)) push(part, "word");
    else push(part, definition.has(before) ? "name" : undefined);
    before = part;
    end = match.index + part.length;
  }
  push(text.slice(end));
  return out;
}

const escapeHtml = (value: string) =>
  value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

export const highlight = (text: string, lang: Code["lang"]): string =>
  tokens(text, lang)
    .map(({ kind, text: part }) =>
      kind ? `<span class="code-${kind}">${escapeHtml(part)}</span>` : escapeHtml(part),
    )
    .join("");
