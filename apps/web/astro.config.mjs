import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readdir, readFile, writeFile } from "node:fs/promises";
import { dirname, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import react from "@astrojs/react";
import tailwindcss from "@tailwindcss/vite";
import AstroPWA from "@vite-pwa/astro";
import { defineConfig } from "astro/config";
import { authPreload } from "../../tools/auth-preload.mjs";
import { bundleAudit } from "../../tools/bundle-audit.mjs";
import { bundleSizes } from "../../tools/bundle-size.mjs";
import { readPathPrecache } from "../../tools/path-precache.mjs";
import {
  readHistoryRegistry,
  verifyPublishedHistory,
} from "../../tools/work-queue-history-verify.mjs";
import { clientMessages } from "./client-messages.mjs";
import { markdownPages } from "./markdown-pages.mjs";
import { optionalRoutes } from "./optional-routes.mjs";
import { precachePlan, runtimeAssetList } from "./pwa-precache.mjs";
import { siteMarkdown } from "./site-markdown.mjs";

const repository = fileURLToPath(new URL("../../", import.meta.url));
const normalWasm = resolve(repository, "packages/sim/wasm");
const selectedWasm = process.env.COGORE_WASM_DIR ? resolve(process.env.COGORE_WASM_DIR) : undefined;
const webOutput = process.env.COGORE_WEB_OUT_DIR
  ? resolve(process.env.COGORE_WEB_OUT_DIR)
  : resolve(repository, "apps/web/dist");
/** The immutable files of this build, for the cache cleanup in the service worker. */
const runtimeAssets = { pathUrls: [], list: undefined };
function serviceWorkerAssets() {
  return {
    name: "cogore-sw-runtime-assets",
    config() {
      if (!runtimeAssets.list) throw new Error("The runtime asset list is not ready.");
      return { define: { __COGORE_RUNTIME_ASSETS__: JSON.stringify(runtimeAssets.list) } };
    },
  };
}
// The precache list (pwa-precache.mjs). The Path hook below adds the Path play pages to
// the ignore list: Path levels load on first use.
const precacheOptions = {
  globDirectory: webOutput,
  ...precachePlan({ pathLevelIds: [] }),
  // The largest precached file is a play page or the core WASM (about 1 MB raw).
  maximumFileSizeToCacheInBytes: 4 * 1024 * 1024,
  buildPlugins: { vite: [serviceWorkerAssets()] },
};
/**
 * A Path module gets checked bytes from the Path loader (packages/sim/src/path-assets.ts).
 * Its glue never fetches the WASM URL, so the site must not ship a second copy of each
 * module: replace the URL with an error before the bundler emits the WASM file.
 */
function pathModuleGlue() {
  return {
    name: "cogore-path-module-glue",
    enforce: "pre",
    transform(code, id) {
      if (!/[\\/]packages[\\/]sim[\\/]src[\\/]path-modules[\\/].+\.js$/.test(id.split("?")[0]))
        return null;
      const next = code.replace(
        /new URL\((['"])[A-Za-z0-9_.-]+\.wasm\1,\s*import\.meta\.url\)/g,
        '(() => { throw new Error("A Path module loads only checked bytes."); })()',
      );
      return next === code ? null : { code: next, map: null };
    },
  };
}
/**
 * The footer build marking: `REV <date> · <short sha>`. The date is the
 * release date (or today). The commit comes from the build environment, then from Git;
 * a build with neither shows the date only.
 */
function buildMark(env = process.env) {
  const day = env.COGORE_RELEASE_DATE ?? new Date().toISOString().slice(0, 10);
  let commit =
    env.COGORE_GIT_SHA ??
    env.GITHUB_SHA ??
    env.CF_PAGES_COMMIT_SHA ??
    env.WORKERS_CI_COMMIT_SHA ??
    env.SOURCE_COMMIT;
  if (!commit) {
    try {
      commit = execFileSync("git", ["rev-parse", "HEAD"], {
        cwd: repository,
        stdio: ["ignore", "pipe", "ignore"],
        timeout: 5_000,
      })
        .toString()
        .trim();
    } catch {
      commit = undefined;
    }
  }
  return {
    date: /^\d{4}-\d{2}-\d{2}$/.test(day) ? day.replaceAll("-", ".") : null,
    sha: /^[0-9a-f]{7,40}$/i.test(commit ?? "") ? commit.slice(0, 7).toLowerCase() : null,
    revision: /^[0-9a-f]{40}$/i.test(commit ?? "") ? commit.toLowerCase() : null,
  };
}
/**
 * CSP for inline scripts: no 'unsafe-inline' and no 'unsafe-eval'. After the
 * build, hash every inline script in the built HTML and put the hashes into `_headers`
 * in place of COGORE_SCRIPT_HASHES, and the API origins in place of COGORE_API_ORIGINS.
 * The build fails when a page has an inline event handler, which a hash cannot allow.
 */
const scriptHashMarker = "COGORE_SCRIPT_HASHES";
const apiMarker = "COGORE_API_ORIGINS";
/** The API origin and its WebSocket origin, for connect-src. */
export function apiOrigins(value = process.env.PUBLIC_API_URL || "https://api.cogore.com") {
  const api = new URL(value);
  return `${api.origin} ${api.protocol === "https:" ? "wss:" : "ws:"}//${api.host}`;
}
export async function inlineScriptHashes(directory) {
  const hashes = new Set();
  const failures = [];
  async function visit(folder) {
    for (const entry of await readdir(folder, { withFileTypes: true })) {
      const path = resolve(folder, entry.name);
      if (entry.isDirectory()) await visit(path);
      else if (entry.name.endsWith(".html")) {
        const html = await readFile(path, "utf8");
        for (const [, attributes, body] of html.matchAll(
          /<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi,
        )) {
          if (/\ssrc\s*=/i.test(attributes)) continue;
          const type = attributes.match(/\stype\s*=\s*["']?([^"'\s>]+)/i)?.[1]?.toLowerCase();
          const runs =
            !type ||
            ["module", "importmap", "text/javascript", "application/javascript"].includes(type);
          if (runs) hashes.add(`'sha256-${createHash("sha256").update(body).digest("base64")}'`);
        }
        if (/<[a-z][^>]*\son[a-z]+\s*=/i.test(html.replace(/<script\b[\s\S]*?<\/script\s*>/gi, "")))
          failures.push(entry.name);
      }
    }
  }
  await visit(directory);
  if (failures.length)
    throw new Error(`Inline event handlers break the CSP: ${failures.slice(0, 5).join(", ")}`);
  return [...hashes].sort();
}
function cspHashes() {
  return {
    name: "cogore-csp-hashes",
    hooks: {
      "astro:build:done": async ({ dir, logger }) => {
        const root = fileURLToPath(dir);
        const file = resolve(root, "_headers");
        const headers = await readFile(file, "utf8");
        if (!headers.includes(scriptHashMarker))
          throw new Error("_headers needs the inline script hash marker.");
        const hashes = await inlineScriptHashes(root);
        await writeFile(
          file,
          headers
            .replaceAll(scriptHashMarker, hashes.join(" "))
            .replaceAll(apiMarker, apiOrigins()),
        );
        logger.info(`Added ${hashes.length} inline script hashes to the CSP in _headers.`);
      },
    },
  };
}
function isolatedWasm() {
  return {
    name: "cogore-isolated-wasm",
    enforce: "pre",
    resolveId(source, importer) {
      if (!selectedWasm || !importer) return null;
      const path = source.startsWith("/")
        ? source
        : resolve(dirname(importer.split("?")[0]), source);
      if (
        path.startsWith(normalWasm + sep) &&
        /cogore_sim(?:_labs|_ext)?_wasm\.(?:js|wasm)$/.test(path)
      )
        return resolve(selectedWasm, path.slice(normalWasm.length + 1));
      return null;
    },
  };
}
export default defineConfig({
  site: "https://cogore.com",
  trailingSlash: "never",
  devToolbar: { enabled: false },
  build: { format: "file" },
  // Blog Markdown: monochrome code, and the HTML rules of site-markdown.mjs.
  markdown: { syntaxHighlight: false },
  ...(process.env.COGORE_WEB_PUBLIC_DIR ? { publicDir: process.env.COGORE_WEB_PUBLIC_DIR } : {}),
  ...(process.env.COGORE_WEB_OUT_DIR ? { outDir: process.env.COGORE_WEB_OUT_DIR } : {}),
  integrations: [
    optionalRoutes(),
    siteMarkdown(),
    {
      name: "cogore-path-precache",
      hooks: {
        "astro:config:done": ({ config, logger }) => {
          // Checks the Path registries and packs. No Path file enters the precache.
          const pathPrecache = readPathPrecache({
            registryDirectory: resolve(repository, "packages/sim/src/path-builds"),
            // Match the page reader, including its explicit content-root override.
            packsDirectory: resolve(process.env.COGORE_CONTENT_PACKS_DIR ?? "public/packs"),
            publicDirectory: fileURLToPath(config.publicDir),
          });
          Object.assign(precacheOptions, precachePlan({ pathLevelIds: pathPrecache.levelIds }));
          runtimeAssets.pathUrls = pathPrecache.entries.map((entry) => entry.url);
          // Astro has installed its existing HTML route transform during config:setup.
          // Append the Path check so ordinary route cache keys stay unchanged.
          precacheOptions.manifestTransforms ??= [];
          precacheOptions.manifestTransforms.push((entries) =>
            pathPrecache.rejectPathFiles(entries),
          );
          logger.info(
            `Path files load on first use: ${pathPrecache.stats.builds} builds, ${pathPrecache.stats.entries} files, ${pathPrecache.stats.transferredBytes} bytes.`,
          );
        },
        "astro:build:done": () => {
          runtimeAssets.list = runtimeAssetList({
            outputDirectory: webOutput,
            pathUrls: runtimeAssets.pathUrls,
          });
        },
      },
    },
    {
      name: "cogore-history-assets",
      hooks: {
        "astro:config:done": async ({ config }) => {
          await verifyPublishedHistory({
            registry: await readHistoryRegistry(
              resolve(repository, "apps/web/src/features/challenges/history/registry.generated.ts"),
            ),
            sourceDirectory: resolve(repository, "packages/sim/history/work-queue-v1"),
            outputDirectory: fileURLToPath(config.publicDir),
          });
        },
      },
    },
    react(),
    cspHashes(),
    markdownPages(),
    bundleSizes({ recordFile: process.env.COGORE_BUNDLE_SIZE_RECORD }),
    AstroPWA({
      outDir: webOutput,
      strategies: "injectManifest",
      srcDir: "src",
      filename: "sw.ts",
      injectRegister: false,
      registerType: "prompt",
      manifest: {
        name: "Cogore",
        short_name: "Cogore",
        description: "Build a system. Run the test. Fix the failure.",
        start_url: "/",
        scope: "/",
        display: "standalone",
        theme_color: "#050505",
        background_color: "#050505",
        icons: [
          { src: "/icon.svg", sizes: "any", type: "image/svg+xml", purpose: "any" },
          {
            src: "/icons/chip-192.png",
            sizes: "192x192",
            type: "image/png",
            purpose: "any",
          },
          {
            src: "/icons/chip-512.png",
            sizes: "512x512",
            type: "image/png",
            purpose: "any",
          },
          {
            src: "/icons/maskable-512.png",
            sizes: "512x512",
            type: "image/png",
            purpose: "maskable",
          },
        ],
        shortcuts: [
          { name: "Continue", url: "/" },
          { name: "Sandbox", url: "/sandbox" },
        ],
      },
      // A shared object: the hooks above complete it before the service worker build.
      injectManifest: precacheOptions,
    }),
  ],
  vite: {
    // One Vite cache per dev server: several servers on one tree must not share a cache.
    // A relative path starts at the repository root. Default: apps/web/node_modules/.vite.
    ...(process.env.COGORE_VITE_CACHE_DIR
      ? { cacheDir: resolve(repository, process.env.COGORE_VITE_CACHE_DIR) }
      : {}),
    define: { __COGORE_BUILD__: JSON.stringify(buildMark()) },
    // The landing 3D hero is one lazy chunk of about 590 KB raw (146 KB gzip).
    build: { chunkSizeWarningLimit: 700 },
    plugins: [
      clientMessages(),
      isolatedWasm(),
      pathModuleGlue(),
      tailwindcss(),
      bundleAudit(),
      authPreload(),
    ],
    // Module workers keep each dynamic import (one Path build's engine glue) as its own
    // chunk. The default iife format inlined all of them into the simulator worker.
    worker: { format: "es", plugins: () => [isolatedWasm(), pathModuleGlue()] },
  },
  compressHTML: false,
});
