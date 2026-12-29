import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import ts from "typescript";

export const noticeLayoutLocales = ["de", "ru", "en-XA"];

export function pseudoNoticeWords(messages) {
  const vowels = { a: "à", e: "é", i: "î", o: "ö", u: "û", A: "À", E: "É", I: "Î", O: "Ö", U: "Û" };
  return Object.fromEntries(
    Object.entries(messages)
      .filter(([key]) =>
        /^(settings\.(notifications|inbox)\.|errors\.offline$|common\.retry$)/u.test(key),
      )
      .map(([key, text]) => [
        key,
        `[${text.replace(/[aeiou]/giu, (letter) => vowels[letter])} ${"·".repeat(Math.ceil(text.length * 0.3))}]`,
      ]),
  );
}

// This changes fixed test labels only. Requests and Notice API data stay real.
export function expandNoticeModule(code, messages) {
  if (!code.includes('"settings.notifications.title"')) return { code, changed: 0 };
  const expanded = pseudoNoticeWords(messages);
  const values = new Map(Object.entries(expanded).map(([key, text]) => [messages[key], text]));
  const source = ts.createSourceFile(
    "notice-labels.js",
    code,
    ts.ScriptTarget.Latest,
    true,
    ts.ScriptKind.JS,
  );
  assert.equal(
    source.parseDiagnostics.length,
    0,
    "The fixed text module must be valid JavaScript.",
  );
  const edits = [];
  const visit = (node) => {
    if (
      (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) &&
      values.has(node.text)
    )
      edits.push({
        start: node.getStart(source),
        end: node.end,
        text: JSON.stringify(values.get(node.text)),
      });
    ts.forEachChild(node, visit);
  };
  visit(source);
  for (const edit of edits.sort((a, b) => b.start - a.start))
    code = code.slice(0, edit.start) + edit.text + code.slice(edit.end);
  return { code, changed: edits.length };
}

export async function installPseudoNotice(page, messages) {
  const modules = [];
  const context = page.context();
  const pattern = /\/_astro\/[^/]+\.js(?:\?.*)?$/u;
  const handler = async (route) => {
    const response = await route.fetch();
    const original = await response.text();
    const result = expandNoticeModule(original, messages);
    if (result.changed) {
      const digest = (value) => createHash("sha256").update(value).digest("hex");
      modules.push({
        path: new URL(route.request().url()).pathname,
        original: digest(original),
        expanded: digest(result.code),
        changed: result.changed,
      });
      await route.fulfill({ response, body: result.code });
    } else await route.fulfill({ response });
  };
  await context.route(pattern, handler);
  return { modules, close: () => context.unroute(pattern, handler) };
}
