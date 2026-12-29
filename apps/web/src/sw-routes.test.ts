import { describe, expect, it } from "vitest";
import { precachePlan, runtimeAssetList, SHELL_LIMIT, shellFiles } from "../pwa-precache.mjs";
import {
  EARLY_PAGES,
  isBuildAsset,
  isContentFile,
  isPathFile,
  isStudyFile,
  oldEntries,
  pageCache,
  pageKey,
  RUNTIME_CACHE,
  staleEntries,
} from "./sw-routes";

describe("service worker routes", () => {
  it("keeps Path play pages and challenge pages in the app page cache", () => {
    for (const path of [
      "/play/metal-01",
      "/fr/play/metal-01",
      "/c/url-shortener",
      "/challenges",
      "/code/parking-lot/practice",
      "/review",
      "/paths/pretraining/test",
    ])
      expect(pageCache(path)).toBe(RUNTIME_CACHE.pages);
  });
  it("keeps read pages in the read cache", () => {
    for (const path of [
      "/",
      "/fr",
      "/about",
      "/learn",
      "/learn/caching",
      "/l/signal-01",
      "/vs/a-b",
      "/blog",
      "/blog/page/2",
      "/blog/a-post",
      "/code",
      "/code/parking-lot",
      "/guides",
      "/guides/a-guide",
    ])
      expect(pageCache(path)).toBe(RUNTIME_CACHE.read);
    expect(pageCache("/blog/rss.xml")).toBeUndefined();
    // The upload scripts are files, not pages.
    expect(pageCache("/code/submit.sh")).toBeUndefined();
  });
  it("knows the study files", () => {
    for (const path of [
      "/study/graph.json",
      "/study/cards/post-training.json",
      "/interview/questions.json",
      "/workshops/beam-search.py",
    ])
      expect(isStudyFile(path)).toBe(true);
    for (const path of ["/study", "/study/a/b/c.json", "/v1/me/study", "/packs/study/a.json"])
      expect(isStudyFile(path)).toBe(false);
  });
  it("never caches live or private pages", () => {
    for (const path of ["/u/alex", "/s/abc", "/embed/abc", "/room/abc", "/daily", "/recover"])
      expect(pageCache(path)).toBeUndefined();
  });
  it("leaves Path files to the Path loader and caches versioned content and build files", () => {
    expect(isPathFile("/packs/path/modules/0123456789abcdef/core.js")).toBe(true);
    expect(isPathFile("/packs/path/dev-path-0123456789abcdef/manifest.json")).toBe(true);
    expect(isPathFile("/packs/path-builds.json")).toBe(true);
    expect(isContentFile("/packs/path/dev-path-0123456789abcdef/manifest.json")).toBe(false);
    expect(isContentFile("/packs/dev-1/fr.json")).toBe(true);
    // The unversioned manifest is precached; a runtime cache must never pin it.
    expect(isContentFile("/packs/manifest.json")).toBe(false);
    expect(isBuildAsset("/_astro/cogore_sim_ext_wasm_bg-abc.wasm")).toBe(true);
  });
  it("removes runtime files that the current build does not have", () => {
    const origin = "https://cogore.com";
    const current = new Set(["/_astro/a.js", "/packs/path/modules/k/core.js"]);
    expect(
      staleEntries(
        [
          `${origin}/_astro/a.js`,
          `${origin}/_astro/old.js`,
          `${origin}/packs/path/modules/k/core.js`,
          "https://other.example/_astro/a.js",
        ],
        current,
        origin,
      ),
    ).toEqual([`${origin}/_astro/old.js`, "https://other.example/_astro/a.js"]);
    expect(oldEntries([1, 2, 3, 4], 3)).toEqual([1]);
    expect(oldEntries([1, 2], 3)).toEqual([]);
  });
});

describe("precache plan", () => {
  it("installs the icons and the manifest, and no page or script", () => {
    const plan = precachePlan({ pathLevelIds: ["metal-01", "light-02"] });
    expect(plan.globPatterns).toEqual([
      "icon.svg",
      "icons/*.png",
      "manifest.webmanifest",
      "packs/manifest.json",
    ]);
    expect(() => precachePlan({ pathLevelIds: ["../x"] })).toThrow("Invalid Path level ID");
  });
  it("measures the shell and stops a build with a shell that is too large", async () => {
    const { mkdtemp, mkdir, writeFile, rm } = await import("node:fs/promises");
    const { tmpdir } = await import("node:os");
    const { join } = await import("node:path");
    const { randomBytes } = await import("node:crypto");
    const root = await mkdtemp(join(tmpdir(), "cogore-sw-shell-"));
    try {
      await mkdir(join(root, "_astro"), { recursive: true });
      await writeFile(join(root, "index.html"), '<script src="/_astro/app.js"></script>');
      await writeFile(join(root, "_astro/app.js"), 'import"./part.js"');
      await writeFile(join(root, "_astro/part.js"), "1");
      await writeFile(join(root, "_astro/other.js"), "2");
      expect([...shellFiles(root).keys()].sort()).toEqual([
        "/_astro/app.js",
        "/_astro/part.js",
        "/index.html",
      ]);
      expect(runtimeAssetList({ outputDirectory: root, pathUrls: [] })).toHaveLength(3);
      await writeFile(join(root, "_astro/part.js"), randomBytes(SHELL_LIMIT));
      expect(() => runtimeAssetList({ outputDirectory: root, pathUrls: [] })).toThrow(
        "The offline shell has",
      );
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  });
  it("opens a page with any query from one saved file", () => {
    for (const path of ["/run", "/train", "/estimate", "/practice"])
      expect(pageCache(path)).toBe(RUNTIME_CACHE.read);
    expect(pageKey("/run/")).toBe("/run");
    expect(pageKey("/index.html")).toBe("/");
    expect(pageKey("/play/signal-01.html")).toBe("/play/signal-01");
    for (const path of EARLY_PAGES) expect(pageCache(path), path).toBeDefined();
  });
  it("lists the runtime files of a build without the Path index", async () => {
    const { mkdtemp, mkdir, writeFile, rm } = await import("node:fs/promises");
    const { tmpdir } = await import("node:os");
    const { join } = await import("node:path");
    const root = await mkdtemp(join(tmpdir(), "cogore-sw-assets-"));
    try {
      await mkdir(join(root, "_astro"), { recursive: true });
      await mkdir(join(root, "packs/v1"), { recursive: true });
      await mkdir(join(root, "packs/path/v2"), { recursive: true });
      for (const name of [
        "_astro/a.js",
        "packs/manifest.json",
        "packs/path-builds.json",
        "packs/v1/fr.json",
        "packs/path/v2/manifest.json",
      ])
        await writeFile(join(root, name), "x");
      expect(
        runtimeAssetList({
          outputDirectory: root,
          pathUrls: ["/packs/path/v2/manifest.json", "/packs/path/modules/k/core.js"],
        }),
      ).toEqual([
        "/_astro/a.js",
        "/packs/manifest.json",
        "/packs/path/modules/k/core.js",
        "/packs/path/v2/manifest.json",
        "/packs/v1/fr.json",
      ]);
      expect(() => runtimeAssetList({ outputDirectory: root, pathUrls: ["/x"] })).toThrow();
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  });
});
