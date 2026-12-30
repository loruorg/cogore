/**
 * Markdown of the site (the blog posts in src/content/blog). A post comes from a commit, so
 * its HTML must not stop the build or break the page rules:
 * - Raw HTML is parsed, so the rules below also apply to it.
 * - No scripts, styles, frames, forms or event handler attributes (the CSP build refuses
 *   inline handlers). No javascript: links.
 * - No links or images to a local host (tools/release-check.mjs refuses them).
 * - The page title is the only H1: a body H1 becomes an H2.
 * - A table scrolls in its own box (`.read-table`). Images load lazily.
 * - No em dash outside code: it becomes a spaced hyphen.
 * Code is not colored (astro.config.mjs: syntaxHighlight off): the design is monochrome.
 */
import { readFileSync } from "node:fs";
import { webpSize } from "./webp-size.mjs";

/** The size of a WebP file in `public/`, so that the browser reserves its space. */
function localImageSize(src) {
  if (typeof src !== "string") return undefined;
  const path = /^(?:https:\/\/cogore\.com)?(\/(?:blog|guides)\/[\w/-]+\.webp)$/.exec(src)?.[1];
  if (!path) return undefined;
  try {
    return webpSize(readFileSync(new URL(`./public${path}`, import.meta.url)));
  } catch {
    // The file comes with a later commit. The image then has no size.
    return undefined;
  }
}
const LOCAL_HOST = /^(?:https?|wss?):\/\/(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\])(?![\w.-])/i;
const REMOVED = new Set([
  "script",
  "noscript",
  "style",
  "link",
  "meta",
  "base",
  "iframe",
  "frame",
  "frameset",
  "object",
  "embed",
  "form",
  "input",
  "button",
  "select",
  "textarea",
]);
const URL_PROPERTIES = ["href", "src", "srcSet", "action", "formAction", "poster", "xLinkHref"];

const unsafeUrl = (value) =>
  typeof value === "string" &&
  (/^\s*(?:javascript|vbscript|data:text\/html)/i.test(value) || LOCAL_HOST.test(value.trim()));

/** The visitor of every element. It changes the tree through `ctx` (satteri hast API). */
export function visitElement(node, ctx) {
  if (REMOVED.has(node.tagName)) {
    ctx.removeNode(node);
    return;
  }
  const properties = node.properties ?? {};
  for (const key of Object.keys(properties)) if (/^on/i.test(key)) ctx.setProperty(node, key, null);
  for (const key of URL_PROPERTIES) {
    if (!unsafeUrl(properties[key])) continue;
    if (node.tagName === "a") {
      ctx.replaceNode(node, [...(node.children ?? [])]);
      return;
    }
    if (node.tagName === "img") {
      ctx.removeNode(node);
      return;
    }
    ctx.setProperty(node, key, null);
  }
  if (node.tagName === "h1") return { ...node, tagName: "h2" };
  if (node.tagName === "img") {
    ctx.setProperty(node, "loading", "lazy");
    ctx.setProperty(node, "decoding", "async");
    const size = localImageSize(properties.src);
    if (size) {
      ctx.setProperty(node, "width", size.width);
      ctx.setProperty(node, "height", size.height);
    }
  }
  if (node.tagName === "table") {
    const parent = ctx.parent(node);
    const wrapped =
      parent?.type === "element" && parent.properties?.className?.includes?.("read-table");
    if (!wrapped)
      ctx.wrapNode(node, {
        type: "element",
        tagName: "div",
        properties: { className: ["read-table"] },
        children: [],
      });
  }
}

export function visitText(node, ctx) {
  if (!node.value.includes("\u2014")) return;
  const parent = ctx.parent(node);
  if (parent?.type === "element" && ["code", "pre", "kbd", "samp"].includes(parent.tagName)) return;
  return { type: "text", value: node.value.replace(/\s*\u2014\s*/g, " - ") };
}

export const markdownHtml = {
  name: "cogore-markdown-html",
  element: { filter: [], visit: visitElement },
  text: visitText,
};

/** Adds the rules above to Astro's Markdown processor. */
export function siteMarkdown() {
  return {
    name: "cogore-site-markdown",
    hooks: {
      "astro:config:setup": ({ config }) => {
        const processor = config.markdown.processor;
        if (processor?.name !== "satteri" || !Array.isArray(processor.options?.hastPlugins))
          throw new Error("The site Markdown rules need the default Markdown processor.");
        processor.options.features.rawHtml = true;
        processor.options.hastPlugins.push(markdownHtml);
      },
    },
  };
}
