import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { gzipSync } from "node:zlib";
import { assetsOf, namedAssets, pageItems } from "./src/features/pwa/assets.ts";
import { SHELL_PAGES } from "./src/sw-routes.ts";

/** The shell of an install must stay below this size, compressed. */
export const SHELL_LIMIT = 2 * 1024 * 1024;

/**
 * The service worker precache holds the icons and the app manifest only. The
 * worker saves pages with the files that they name (src/features/pwa/keep.ts): the open page
 * and the shell at install, the main pages later, a path when the visitor asks for it.
 */
export function precachePlan({ pathLevelIds }) {
  for (const id of pathLevelIds)
    if (!/^[a-z0-9]+(?:-[a-z0-9]+)*$/u.test(id)) throw new Error(`Invalid Path level ID: ${id}`);
  return {
    globPatterns: ["icon.svg", "icons/*.png", "manifest.webmanifest", "packs/manifest.json"],
    globIgnores: [],
  };
}

function files(root, folder) {
  const directory = path.join(root, folder);
  if (!existsSync(directory)) return [];
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const name = `${folder}/${entry.name}`;
    if (entry.isDirectory()) return files(root, name);
    return entry.isFile() ? [`/${name}`] : [];
  });
}

/** The files that the install saves for the shell, with their compressed size. */
export function shellFiles(outputDirectory) {
  const sizes = new Map();
  const read = (name) => {
    const file = path.join(outputDirectory, name);
    if (!existsSync(file)) return undefined;
    const bytes = readFileSync(file);
    sizes.set(`/${name}`, name.endsWith(".woff2") ? bytes.length : gzipSync(bytes).length);
    return bytes.toString("utf8");
  };
  for (const page of SHELL_PAGES) {
    const html = read(`${page.slice(1) || "index"}.html`) ?? "";
    const items = pageItems(page, html);
    const queue = namedAssets(html);
    for (let file = queue.pop(); file; file = queue.pop()) {
      const name = `_astro/${file}`;
      if (sizes.has(`/${name}`)) continue;
      queue.push(...assetsOf(file, read(name) ?? "", items));
    }
  }
  return sizes;
}

/**
 * The immutable files of this build that runtime caches may keep: hashed build assets,
 * content pack files and the checked Path files. The service worker removes other entries
 * from these caches. The build stops when the shell is too large for an install.
 */
export function runtimeAssetList({ outputDirectory, pathUrls }) {
  const shell = [...shellFiles(outputDirectory).values()].reduce((sum, size) => sum + size, 0);
  if (shell > SHELL_LIMIT)
    throw new Error(`The offline shell has ${shell} bytes. Keep it below ${SHELL_LIMIT}.`);
  const list = new Set(files(outputDirectory, "_astro"));
  for (const name of files(outputDirectory, "packs"))
    if (!name.startsWith("/packs/path/") && name !== "/packs/path-builds.json") list.add(name);
  for (const url of pathUrls) {
    if (!url.startsWith("/packs/path/")) throw new Error(`Invalid Path file URL: ${url}`);
    list.add(url);
  }
  return [...list].sort();
}
