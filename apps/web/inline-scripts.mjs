/**
 * The inline scripts of a built page that run, and whether the page has an inline event
 * handler. A browser also ends a script at `</script x>`, so the end tag can hold more text.
 */
export function inlineScripts(html) {
  const scripts = [];
  const markup = [];
  let end = 0;
  for (const match of html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\b[^>]*>/gi)) {
    const [element, attributes, body] = match;
    // The text before and after a script stays apart: together it could look like a tag.
    markup.push(html.slice(end, match.index), `<script${attributes}>`);
    end = match.index + element.length;
    if (/\ssrc\s*=/i.test(attributes)) continue;
    const type = attributes.match(/\stype\s*=\s*["']?([^"'\s>]+)/i)?.[1]?.toLowerCase();
    if (
      !type ||
      ["module", "importmap", "text/javascript", "application/javascript"].includes(type)
    )
      scripts.push(body);
  }
  markup.push(html.slice(end));
  return { scripts, handler: markup.some((part) => /<[a-z][^>]*\son[a-z]+\s*=/i.test(part)) };
}
