import { ALIASES, copyPath, lookup } from "./pages.mjs";
import { namedPage, searchPages, similarPages } from "./similar.mjs";

/**
 * The pages of the site for the MCP server (packages/study/src/mcp): it finds them with the
 * indexes of the build and reads their Markdown copies.
 */

const SITE = "https://cogore.com";
const file = (env, path) => env.ASSETS.fetch(new Request(new URL(path, SITE)));

let texts;
/** search-index.json of the build, read once. A failed read is not kept. */
function textWords(env) {
  texts ??= file(env, "/search-index.json")
    .then((response) =>
      response.ok ? response.json() : Promise.reject(new Error(`search-index.json: ${response.status}`)),
    )
    .catch((error) => {
      texts = undefined;
      throw error;
    });
  return texts;
}

async function pageIndexOf(env) {
  const index = await lookup(env);
  if (!index) throw new Error("page-index.json cannot be read");
  return index;
}

/** The path in a URL, a path or the last part of one, with no `.md`, query or fragment. */
function pathOf(address) {
  let path;
  try {
    path = decodeURIComponent(new URL(address, `${SITE}/`).pathname);
  } catch {
    path = address;
  }
  const bare = path.replace(/\/+$/, "").replace(/\.(?:html?|mdx?)$/, "").toLowerCase();
  return bare === "" || bare === "/index" ? "/" : bare;
}

export const siteLibrary = (env) => ({
  async search(query, limit, prefix) {
    const [index, words] = await Promise.all([pageIndexOf(env), textWords(env)]);
    return searchPages(index, words, query, limit, (path) => path.startsWith(prefix));
  },
  async read(address) {
    const index = await pageIndexOf(env);
    const path = pathOf(address);
    const at = (wanted) => {
      const row = index.pages.find(([known]) => known === wanted);
      return row && { path: row[0], title: row[1], line: row[2], copy: row[3] };
    };
    const page = at(path) ?? at(ALIASES.get(path)) ?? namedPage(index, path);
    if (!page) return { similar: similarPages(index, path, 5) };
    if (!page.copy) return { live: page };
    const response = await file(env, copyPath(page.path));
    if (!response.ok) throw new Error(`${copyPath(page.path)}: ${response.status}`);
    return { path: page.path, text: await response.text() };
  },
});
