import ts from "typescript";

/** UI text that needs a catalog key. Content files are checked by the content CLI. */
export function sourceLiterals(source, file) {
  const findings = [];
  const add = (start, text) => {
    const value = text.replace(/\s+/g, " ").trim();
    if (!/[\p{L}]/u.test(value)) return;
    const line = source.slice(0, start).split("\n").length;
    findings.push(`${file}:${line}: ${value.slice(0, 100)}`);
  };
  if (file.endsWith(".astro")) {
    const template = source
      .replace(/^---[\s\S]*?---/, (part) => " ".repeat(part.length))
      .replace(/<!--[\s\S]*?-->|<(script|style)\b[^>]*>[\s\S]*?<\/\1>/g, (part) =>
        " ".repeat(part.length),
      );
    // The arrow of a function is not the end of a tag.
    for (const match of template.matchAll(/(?<!=)>([^<>{}]+)</g)) add(match.index, match[1]);
    for (const match of template.matchAll(/(?:aria-label|placeholder|title)\s*=\s*(["'])(.*?)\1/g))
      add(match.index, match[2]);
    return findings;
  }
  const tree = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  function visit(node) {
    if (ts.isJsxText(node)) add(node.getStart(tree), node.text);
    if (
      ts.isJsxAttribute(node) &&
      ["aria-label", "placeholder", "title", "alt"].includes(node.name.getText(tree))
    ) {
      const value = node.initializer;
      if (value && ts.isStringLiteral(value)) add(value.getStart(tree), value.text);
    }
    if (
      ts.isCallExpression(node) &&
      /^(setStatus|setError|setMessage|alert|confirm|toast)$/.test(node.expression.getText(tree))
    ) {
      const value = node.arguments[0];
      if (value && (ts.isStringLiteral(value) || ts.isNoSubstitutionTemplateLiteral(value)))
        add(value.getStart(tree), value.text);
    }
    ts.forEachChild(node, visit);
  }
  visit(tree);
  return findings;
}
