/**
 * Finds the build files that a page needs, from the text of the built files. The service
 * worker uses it to save a page with its code, and the build uses it to measure the shell.
 */
export const ASSET_FOLDER = "/_astro/";
const FILE = "[\\w.~@-]+\\.(?:js|css|woff2|wasm)";
const LOCALE_FILE = /^(?:fr|de|zh|ja|es|pt|ko|it|ru|tr)\./u;
/** Font files of other scripts. The browser loads and keeps one when a page shows its letters. */
const OTHER_SCRIPT_FONT = /-(?:cyrillic|cyrillic-ext|latin-ext|vietnamese|symbols2)\./u;
/**
 * Large files that only some pages need. A page that uses one loads it itself, and the
 * worker keeps it from then on.
 */
const ON_USE =
  /^(?:scene-live|cogore_sim_(?:ext|labs)_wasm(?:_bg)?|path-play-builds|worker-history)[.-]/u;

/** A file that is saved in advance, not only when the browser asks for it. */
export const savedInAdvance = (file: string): boolean =>
  !LOCALE_FILE.test(file) && !OTHER_SCRIPT_FONT.test(file) && !ON_USE.test(file);

/** The build files that a built HTML page or a style sheet names. */
export function namedAssets(text: string): string[] {
  const found = text.matchAll(new RegExp(`/_astro/(${FILE})`, "gu"));
  return [...new Set([...found].map((match) => match[1] ?? ""))].filter(savedInAdvance);
}

const BUILD_FILE = new RegExp(`^${FILE}$`, "u");

const LOADER = /^:\(\)=>[\w$]*\(?(?:\(\)=>)?import\($/u;
const DEPENDENCIES = /^\),__vite__mapDeps\(\[([\d,]*)\]\)/u;

/** The items that a page shows: the one of its address, and the labs inside it. */
export function pageItems(path: string, html: string): ReadonlySet<string> {
  const labs = [...html.matchAll(/data-lab="([a-z0-9-]+)"/gu)].map((match) => match[1] ?? "");
  return new Set([path.split("/").at(-1) ?? "", ...labs]);
}

/**
 * The build files that a built script loads, now or later. A map from item files to scripts
 * (one per lab) gives only the entries of `items`.
 */
export function scriptAssets(
  code: string,
  items: ReadonlySet<string>,
  simulator = false,
): string[] {
  // A simulator worker can start before the service worker takes control. Its own cache
  // keeps the WASM bytes, but import() needs the JavaScript loaders on a cold restart.
  const keep = (name: string) =>
    savedInAdvance(name) ||
    (simulator && /^(?:path-play-builds|cogore_sim_(?:ext|labs)_wasm)[.-].+\.js$/u.test(name));
  const found = new Set<string>();
  const urls = new Set<string>();
  const lazy = new Set<string>();
  const list = /m\.f=\[([^\]]*)\]/u.exec(code)?.[1] ?? "";
  const bundle = [...list.matchAll(/["'`]([^"'`]+)["'`]/gu)].map(
    (match) => match[1]?.split("/").at(-1) ?? "",
  );
  // A whole-bundle import expression can exhaust the Firefox worker stack. Match only the
  // file and its adjacent tokens. A keyed loader names the lab in the preceding string.
  const parts = code.split(/["'`]/u);
  for (let i = 1; i < parts.length - 1; i++) {
    const path = parts[i] ?? "";
    if (path.startsWith(ASSET_FOLDER)) {
      const file = path.slice(ASSET_FOLDER.length);
      if (BUILD_FILE.test(file)) urls.add(file);
      continue;
    }
    if (!path.startsWith("./")) continue;
    const name = path.slice(2);
    if (!BUILD_FILE.test(name)) continue;
    const before = (parts[i - 1] ?? "").trimEnd();
    if (/\b(?:from|import)$/u.test(before.slice(-7))) {
      found.add(name);
      continue;
    }
    if (!before.endsWith("import(") || !keep(name)) continue;
    const after = (parts[i + 1] ?? "").trimStart();
    if (!after.startsWith(")")) continue;
    const key = LOADER.test(before) ? parts[i - 2] : undefined;
    if (key && !key.split("/").some((part) => items.has(part))) continue;
    lazy.add(name);
    const needs = DEPENDENCIES.exec(after)?.[1];
    for (const index of needs?.split(",") ?? []) {
      const file = bundle[Number(index)];
      if (index && file) lazy.add(file);
    }
  }
  return [...new Set([...found, ...urls, ...lazy])].filter(keep);
}

/** The build files that one built file needs. */
export const assetsOf = (
  file: string,
  text: string,
  items: ReadonlySet<string>,
  simulator = false,
): string[] =>
  file.endsWith(".js")
    ? scriptAssets(text, items, simulator)
    : file.endsWith(".css")
      ? namedAssets(text)
      : [];

// Keep install requests within a single origin's HTTP connection limit.
const ASSET_READS = 6;

/** Every build file of a page, with the files that its scripts and styles load. */
export async function pageClosure(
  html: string,
  path: string,
  read: (file: string) => Promise<string | undefined>,
): Promise<string[]> {
  const items = pageItems(path, html);
  const simulator = /^\/(?:[a-z]{2}\/)?(?:play|c)\//u.test(path);
  const found = new Set<string>();
  let next = namedAssets(html);
  while (next.length) {
    for (const file of next) found.add(file);
    const sources = next.filter((file) => /\.(?:js|css)$/u.test(file));
    const imports = new Set<string>();
    for (let index = 0; index < sources.length; index += ASSET_READS) {
      const files = sources.slice(index, index + ASSET_READS);
      const dependencies = await Promise.all(
        files.map(async (file) => assetsOf(file, (await read(file)) ?? "", items, simulator)),
      );
      for (const file of dependencies.flat()) if (!found.has(file)) imports.add(file);
    }
    next = [...imports];
  }
  return [...found];
}
