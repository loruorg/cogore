/**
 * Build only. The small Markdown set of a write-up as HTML: headings (as h4, under the
 * "Approach" h3), paragraphs, "-" and "1." lists, fenced code, inline code, bold, italic
 * and links. Raw HTML is escaped, so the text cannot add tags. Links keep only http(s)
 * and site paths.
 */
const escapeHtml = (value: string) =>
  value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");

function inline(source: string): string {
  const parts = source.split(/(`[^`]+`)/u);
  return parts
    .map((part) => {
      if (/^`[^`]+`$/u.test(part)) return `<code>${escapeHtml(part.slice(1, -1))}</code>`;
      return escapeHtml(part)
        .replace(/\[([^\]]+)\]\(([^)\s]+)\)/gu, (_whole, label: string, href: string) =>
          /^(?:https?:\/\/|\/(?!\/))/u.test(href) ? `<a href="${href}">${label}</a>` : label,
        )
        .replace(/\*\*([^*]+)\*\*/gu, "<strong>$1</strong>")
        .replace(/(^|[^*\w])\*([^*\s][^*]*)\*(?![*\w])/gu, "$1<em>$2</em>")
        .replace(/(^|[^_\w])_([^_\s][^_]*)_(?![_\w])/gu, "$1<em>$2</em>");
    })
    .join("");
}

export function markdownHtml(source: string): string {
  const lines = source.replace(/\r\n?/gu, "\n").split("\n");
  const html: string[] = [];
  let paragraph: string[] = [];
  let list: { tag: "ul" | "ol"; items: string[] } | null = null;
  const flush = () => {
    if (paragraph.length) html.push(`<p>${inline(paragraph.join(" "))}</p>`);
    paragraph = [];
    if (list)
      html.push(
        `<${list.tag}>${list.items.map((item) => `<li>${inline(item)}</li>`).join("")}</${list.tag}>`,
      );
    list = null;
  };
  for (let index = 0; index < lines.length; index++) {
    const line = lines[index] ?? "";
    const fence = line.match(/^\s*(```|~~~)/u);
    if (fence) {
      flush();
      const code: string[] = [];
      for (
        index++;
        index < lines.length && !lines[index]?.trim().startsWith(fence[1] ?? "");
        index++
      )
        code.push(lines[index] ?? "");
      html.push(`<pre><code>${escapeHtml(code.join("\n"))}</code></pre>`);
      continue;
    }
    const heading = line.match(/^(#{1,6})\s+(.+?)\s*#*\s*$/u);
    if (heading) {
      flush();
      html.push(`<h4>${inline(heading[2] ?? "")}</h4>`);
      continue;
    }
    const item = line.match(/^\s*(?:([-*+])|(\d+)[.)])\s+(.*)$/u);
    if (item) {
      const tag = item[1] ? "ul" : "ol";
      if (paragraph.length || (list && list.tag !== tag)) flush();
      list ??= { tag, items: [] };
      list.items.push(item[3] ?? "");
      continue;
    }
    if (!line.trim()) {
      flush();
      continue;
    }
    // A wrapped line inside a list item continues that item.
    if (list && /^\s+\S/u.test(line)) {
      const items = list.items;
      items[items.length - 1] = `${items.at(-1) ?? ""} ${line.trim()}`;
      continue;
    }
    if (list) flush();
    paragraph.push(line.trim());
  }
  flush();
  return html.join("\n");
}
