import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { brotliCompressSync, constants, gzipSync } from "node:zlib";
import { measureAll } from "./bundle-size.mjs";
import { sourceLiterals } from "./i18n-source.mjs";
import { checkRoutes } from "./route-manifest-check.mjs";
import { checkCrawlFiles, checkSeo, checkSeoImages } from "./seo-check.mjs";

const manifest = [
  { path: "/boards/{id}", method: "get", implementation: "implemented" },
  { path: "/boards/{id}", method: "delete", implementation: "pending" },
];
const routing =
  '.route("/v1/boards/{id}", axum::routing::get(crate::handlers::boards::read).delete(crate::routes::delete_board))';

test("route check verifies methods, dynamic paths, stubs, duplicates and both directions", () => {
  assert.deepEqual(checkRoutes(routing, manifest), []);
  assert.match(
    checkRoutes(routing, [{ ...manifest[0], method: "post" }, manifest[1]]).join("\n"),
    /has no route/,
  );
  assert.match(
    checkRoutes(routing, [manifest[0], { ...manifest[1], implementation: "implemented" }]).join(
      "\n",
    ),
    /Stub marked implemented/,
  );
  assert.match(checkRoutes(routing + routing, manifest).join("\n"), /Duplicate route/);
  assert.match(
    checkRoutes(routing, manifest.slice(0, 1)).join("\n"),
    /Route missing from manifest/,
  );
  assert.match(checkRoutes("", []).join("\n"), /empty/);
});

function page(title = "Page", route = "/", description = "A".repeat(125)) {
  const meta = {
    description,
    robots: "index, follow",
    "og:title": title,
    "og:description": description,
    "og:url": `https://cogore.com${route}`,
    "og:type": "website",
    "og:image": "https://cogore.com/og/board/image.png",
    "og:image:width": "1200",
    "og:image:height": "630",
    "og:image:alt": "System board",
    "og:locale": "en_US",
    "twitter:card": "summary_large_image",
  };
  return `<html lang="en"><head><title>${title}</title>${Object.entries(meta)
    .map(([key, value]) => `<meta name="${key}" content="${value}">`)
    .join(
      "",
    )}<link rel="canonical" href="https://cogore.com${route}"><link rel="alternate" hreflang="en" href="https://cogore.com${route}"><link rel="alternate" hreflang="x-default" href="https://cogore.com${route}"><script type="application/ld+json">{"@context":"https://schema.org","@type":"VideoGame"}</script></head><body><h1>${title}</h1></body></html>`;
}

test("SEO check rejects wrong route policy, metadata conflicts and dead alternates", () => {
  const failures = (html, file = "index.html") => checkSeo([{ file, html }]).join("\n");
  assert.match(failures(page("Settings", "/settings"), "settings.html"), /Route requires noindex/);
  assert.match(
    failures(page().replace("index, follow", "noindex, follow")),
    /Route requires index/,
  );
  assert.match(
    failures(page().replace("</title>", "</title><title>Duplicate</title>")),
    /one title/,
  );
  assert.match(
    failures(page().replace("</head>", '<meta name="description" content="Other"></head>')),
    /Duplicate description tag/,
  );
  assert.match(
    failures(page().replace("index, follow", "index, noindex, follow")),
    /explicit index policy/,
  );
  assert.match(
    failures(page().replace('href="https://cogore.com/"', 'href="https://cogore.com/map"')),
    /another page/,
  );
  assert.match(failures(page().replace('content="1200"', 'content="400"')), /1200 by 630/);
  assert.match(
    failures(page().replace('name="og:title" content="Page"', 'name="og:title" content="Wrong"')),
    /must match/,
  );
  assert.match(
    failures(page().replace('href="https://cogore.com/"', 'href="https://other.test/"')),
    /Invalid canonical/,
  );
  assert.match(
    failures(
      page().replace(
        "</head>",
        '<link rel="alternate" hreflang="fr" href="https://cogore.com/fr"></head>',
      ),
    ),
    /no built page/,
  );
  assert.match(
    failures(
      page().replace(
        "</head>",
        '<link rel="alternate" hreflang="en" href="https://cogore.com/"></head>',
      ),
    ),
    /Duplicate language alternate/,
  );
  assert.match(
    failures(page().replace('"@context":"https://schema.org",', "")),
    /schema.org context/,
  );
  assert.match(
    failures(page().replace('"@type":"VideoGame"', '"@type":"FAQPage"')),
    /unsupported page type/,
  );
  assert.deepEqual(
    checkSeo([{ file: "index.html", html: page("Page", "/", "&#x5409;".repeat(125)) }]),
    [],
  );
});

test("SEO image check reads built PNG bytes and rejects missing or false dimensions", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "cogore-seo-image-"));
  const pages = [{ file: "index.html", html: page() }];
  try {
    assert.match((await checkSeoImages(pages, root)).join("\n"), /image is missing/);
    await mkdir(path.join(root, "og/board"), { recursive: true });
    const file = path.join(root, "og/board/image.png");
    const header = Buffer.alloc(33);
    Buffer.from("89504e470d0a1a0a", "hex").copy(header);
    header.write("IHDR", 12, "ascii");
    header.writeUInt32BE(1200, 16);
    header.writeUInt32BE(630, 20);
    await writeFile(file, header);
    // The browser suite also decodes the real generated image, not just its header.
    assert.deepEqual(await checkSeoImages(pages, root), []);
    header.writeUInt32BE(400, 16);
    await writeFile(file, header);
    assert.match((await checkSeoImages(pages, root)).join("\n"), /1200 by 630 PNG/);
    await writeFile(file, "not a PNG");
    assert.match((await checkSeoImages(pages, root)).join("\n"), /1200 by 630 PNG/);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("SEO language alternates must point to indexable pages and link back", () => {
  const english = page().replace(
    "</head>",
    '<link rel="alternate" hreflang="fr" href="https://cogore.com/fr"></head>',
  );
  const french = page("French page", "/fr")
    .replace('lang="en"', 'lang="fr"')
    .replace('content="en_US"', 'content="fr_FR"')
    .replace('hreflang="en"', 'hreflang="fr"')
    .replace(
      'hreflang="x-default" href="https://cogore.com/fr"',
      'hreflang="x-default" href="https://cogore.com/"',
    )
    .replace("</head>", '<link rel="alternate" hreflang="en" href="https://cogore.com/"></head>');
  const check = (html) =>
    checkSeo([
      { file: "index.html", html: english },
      { file: "fr.html", html },
    ]);
  assert.deepEqual(check(french), []);
  assert.match(
    check(
      french.replace('<link rel="alternate" hreflang="en" href="https://cogore.com/">', ""),
    ).join("\n"),
    /must link back/,
  );
  assert.match(check(french.replace('lang="fr"', 'lang="de"')).join("\n"), /target language/);
  assert.match(
    check(french.replace("index, follow", "noindex, follow")).join("\n"),
    /must be indexable/,
  );
});

test("a page name that ends in index is its own route", () => {
  const failures = checkSeo([
    { file: "learn/geospatial-index.html", html: page("Geo", "/learn/geospatial-index") },
    { file: "learn/index.html", html: page("Learn", "/learn") },
  ]).join("\n");
  assert.doesNotMatch(failures, /canonical to another page|alternate has no built page/);
});

test("only the shared not-found document omits its canonical", () => {
  const error = page("Not found", "/404")
    .replace("index, follow", "noindex, follow")
    .replace('<link rel="canonical" href="https://cogore.com/404">', "");
  assert.deepEqual(checkSeo([{ file: "404.html", html: error }]), []);
  assert.match(
    checkSeo([
      {
        file: "404.html",
        html: error.replace("</head>", '<link rel="canonical" href="https://cogore.com/"></head>'),
      },
    ]).join("\n"),
    /must not canonicalize/,
  );
  assert.match(
    checkSeo([{ file: "settings.html", html: error }]).join("\n"),
    /Expected one canonical/,
  );
});

test("SEO check takes the description, image and JSON-LD of a blog post as written", () => {
  const post = page("Post", "/blog/a-post", "A".repeat(170))
    .replace(
      '<meta name="og:image" content="https://cogore.com/og/board/image.png">',
      '<meta name="og:image" content="https://images.example/cover.jpg">',
    )
    .replace('<meta name="og:image:width" content="1200">', "")
    .replace('<meta name="og:image:height" content="630">', "")
    .replace(
      '{"@context":"https://schema.org","@type":"VideoGame"}',
      '{"@context":"https://schema.org","@graph":[]}',
    );
  assert.deepEqual(checkSeo([{ file: "blog/a-post.html", html: post }]), []);
  assert.match(
    checkSeo([
      { file: "blog/a-post.html", html: post.replace("index, follow", "noindex, follow") },
    ]).join("\n"),
    /Route requires index/,
  );
  // The blog index follows its posts; later list pages are noindex.
  const list = page("Blog", "/blog").replace('"@type":"VideoGame"', '"@type":"Blog"');
  assert.deepEqual(checkSeo([{ file: "blog.html", html: list }]), []);
  assert.deepEqual(
    checkSeo([{ file: "blog.html", html: list.replace("index, follow", "noindex, follow") }]),
    [],
  );
  assert.match(
    checkSeo([{ file: "blog/page/2.html", html: page("Blog 2", "/blog/page/2") }]).join("\n"),
    /Route requires noindex/,
  );
  // Other pages keep their rules.
  assert.match(
    checkSeo([
      { file: "index.html", html: page().replace('"@type":"VideoGame"', '"@type":"Blog"') },
    ]).join("\n"),
    /unsupported page type/,
  );
});

test("SEO check indexes guides with their article and collection types", () => {
  const guide = page("Guide", "/guides/a-guide").replace(
    '"@type":"VideoGame"',
    '"@type":"TechArticle"',
  );
  assert.deepEqual(checkSeo([{ file: "guides/a-guide.html", html: guide }]), []);
  assert.match(
    checkSeo([
      { file: "guides/a-guide.html", html: guide.replace("index, follow", "noindex, follow") },
    ]).join("\n"),
    /Route requires index/,
  );
  // A guide keeps the site rules for its description and its local preview image.
  assert.match(
    checkSeo([
      {
        file: "guides/a-guide.html",
        html: guide.replaceAll("A".repeat(125), "A".repeat(170)),
      },
    ]).join("\n"),
    /Description must have 120 to 155 characters/,
  );
  const index = page("Guides", "/guides").replace(
    '"@type":"VideoGame"',
    '"@type":"CollectionPage"',
  );
  assert.deepEqual(checkSeo([{ file: "guides.html", html: index }]), []);
  // Other pages keep their types.
  assert.match(
    checkSeo([
      { file: "index.html", html: page().replace('"@type":"VideoGame"', '"@type":"TechArticle"') },
    ]).join("\n"),
    /unsupported page type/,
  );
});

test("crawl check requires a complete index, source link, version dates and unique indexable URLs", async () => {
  const pages = [
    { file: "index.html", html: page() },
    {
      file: "404.html",
      html: page("Not found", "/404").replace("index, follow", "noindex, follow"),
    },
  ];
  const assets = {
    "robots.txt": "User-agent: *\nAllow: /\nSitemap: https://cogore.com/sitemap.xml\n",
    "llms.txt":
      "Cogore is a system design game.\nLicense: MIT.\nSource: [Repository](https://example.test/project)\n",
    "sitemap.xml":
      '<sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"><sitemap><loc>https://cogore.com/sitemap-en-site.xml</loc></sitemap></sitemapindex>',
    "sitemap-en-site.xml":
      '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"><url><loc>https://cogore.com/</loc><lastmod>2026-10-04</lastmod></url></urlset>',
  };
  const run = (patch = {}, inputPages = pages) =>
    checkCrawlFiles(inputPages, async (name) => {
      const value = { ...assets, ...patch }[name];
      if (value === undefined) throw new Error("Missing file");
      return value;
    });
  assert.deepEqual(await run(), []);
  assert.match((await run({ "robots.txt": undefined })).join("\n"), /Missing crawl file/);
  assert.match(
    (await run({ "robots.txt": `${assets["robots.txt"]}Disallow: /\n` })).join("\n"),
    /Allow all/,
  );
  assert.match(
    (await run({ "llms.txt": "Cogore is a system design game.\nLicense: MIT.\n" })).join("\n"),
    /source link/,
  );
  assert.deepEqual(
    await run({
      "sitemap-en-site.xml": assets["sitemap-en-site.xml"].replace(/<lastmod>.*?<\/lastmod>/, ""),
    }),
    [],
  );
  assert.match(
    (
      await run({
        "sitemap-en-site.xml": assets["sitemap-en-site.xml"].replace("2026-10-04", "2026-02-30"),
      })
    ).join("\n"),
    /Invalid lastmod/,
  );
  assert.match(
    (
      await run({
        "sitemap-en-site.xml": assets["sitemap-en-site.xml"].replace(
          "</urlset>",
          "<url><loc>https://cogore.com/</loc><lastmod>2026-10-04</lastmod></url></urlset>",
        ),
      })
    ).join("\n"),
    /exactly one sitemap/,
  );
  assert.match(
    (
      await run({
        "sitemap-en-site.xml": assets["sitemap-en-site.xml"].replace(
          "https://cogore.com/</loc>",
          "https://cogore.com/404</loc>",
        ),
      })
    ).join("\n"),
    /not a built indexable page/,
  );
  assert.match(
    (
      await run({
        "sitemap-en-site.xml": assets["sitemap-en-site.xml"].replace(
          "https://cogore.com/</loc>",
          "https://cogore.com/?q=1</loc>",
        ),
      })
    ).join("\n"),
    /Invalid canonical page URL/,
  );
  assert.match((await run({}, pages.slice(0, 1))).join("\n"), /Missing HTTP error document/);
});

test("SEO check accepts a full head and rejects missing or duplicate page data", () => {
  assert.deepEqual(checkSeo([{ file: "index.html", html: page() }]), []);
  assert.match(
    checkSeo([
      { file: "index.html", html: page().replace('name="og:title"', 'name="unused"') },
    ]).join("\n"),
    /Missing og:title/,
  );
  assert.match(
    checkSeo([
      { file: "index.html", html: page() },
      { file: "map.html", html: page("Page", "/map") },
    ]).join("\n"),
    /Duplicate title/,
  );
  assert.match(
    checkSeo([{ file: "index.html", html: page("Page", "/", "short") }]).join("\n"),
    /120 to 155/,
  );
  assert.match(
    checkSeo([{ file: "map.html", html: page("Map", "/map/") }]).join("\n"),
    /trailing slash/,
  );
  assert.match(
    checkSeo([
      { file: "settings.html", html: page().replace("index, follow", "noindex, follow") },
    ]).join("\n"),
    /another page/,
  );
  assert.match(checkSeo([]).join("\n"), /No built HTML/);
});

test("i18n source check finds visible text and status literals without flagging catalog calls", () => {
  const literals = sourceLiterals(
    'const View=()=> <><button aria-label="Add part">Place</button><input placeholder="Name" /></>; setStatus("Saved.");',
    "View.tsx",
  );
  assert.equal(literals.length, 4);
  assert.deepEqual(
    sourceLiterals(
      'const View=()=> <button aria-label={t("board.add")}>{t("board.place")}</button>;',
      "View.tsx",
    ),
    [],
  );
  assert.equal(
    sourceLiterals(
      '---\nconst title="Build data";\n---\n<main><h1>Play now</h1></main>',
      "index.astro",
    ).length,
    1,
  );
});

test("i18n CLI warns by default, fails in strict mode, and accepts catalog-based UI", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "cogore-i18n-check-"));
  try {
    await mkdir(path.join(root, "packages/i18n/messages"), { recursive: true });
    await mkdir(path.join(root, "apps/web/src"), { recursive: true });
    for (const locale of ["en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr"])
      await writeFile(
        path.join(root, `packages/i18n/messages/${locale}.json`),
        JSON.stringify({ "common.save": "Save" }),
      );
    const file = path.join(root, "apps/web/src/View.tsx");
    await writeFile(file, "export const View=()=> <button>Save</button>;");
    const run = (args) =>
      spawnSync(process.execPath, ["tools/i18n-check.mjs", `--root=${root}`, ...args], {
        encoding: "utf8",
      });
    const warning = run([]);
    assert.equal(warning.status, 0, warning.stderr);
    assert.match(warning.stderr, /Warning: 1 UI literals/);
    const strict = run(["--strict"]);
    assert.equal(strict.status, 1);
    assert.match(strict.stderr, /View.tsx:1/);
    await writeFile(file, 'export const View=()=> <button>{t("common.save")}</button>;');
    assert.equal(run(["--strict"]).status, 0);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("route check reads the actual contract body for a non-stub endpoint", () => {
  const source = '.route("/robots.txt", axum::routing::get(crate::routes::robots))';
  const manifest = [{ path: "/robots.txt", method: "get", implementation: "implemented" }];
  assert.deepEqual(
    checkRoutes(
      source,
      manifest,
      'pub async fn robots() -> &\'static str {\n "User-agent: *\\nDisallow: /\\n"\n}',
    ),
    [],
  );
  assert.match(
    checkRoutes(
      source,
      manifest,
      "pub async fn robots() -> Response {\n problem_response(ApiError::NotImplemented, &id.0)\n}",
    ).join("\n"),
    /Stub marked implemented/,
  );
});

test("request-time metadata exception is limited to complete share, Daily and profile shells", () => {
  const shell =
    '<html><head><title>COGORE_SHARE_TITLE | Cogore</title><meta name="description" content="COGORE_SHARE_DESCRIPTION"></head><body><!--COGORE_SHARE_BODY--><script>COGORE_SHARE_DATA</script></body></html>';
  assert.deepEqual(
    checkSeo([
      { file: "s.html", html: shell },
      { file: "embed.html", html: shell },
      { file: "daily.html", html: shell.replaceAll("SHARE", "DAILY") },
      { file: "u.html", html: shell.replaceAll("SHARE", "PROFILE") },
    ]),
    [],
  );
  assert.match(
    checkSeo([{ file: "s.html", html: "<html></html>" }]).join("\n"),
    /Missing request-time shell marker/,
  );
  assert.match(checkSeo([{ file: "other/index.html", html: shell }]).join("\n"), /canonical/);
  assert.match(
    checkSeo([{ file: "u/other/index.html", html: shell.replaceAll("SHARE", "PROFILE") }]).join(
      "\n",
    ),
    /canonical/,
  );
  assert.match(
    checkSeo([{ file: "u.html", html: shell }]).join("\n"),
    /Missing request-time shell marker/,
  );
  assert.match(
    checkSeo([{ file: "daily.html", html: shell }]).join("\n"),
    /Missing request-time shell marker/,
  );
  for (const tag of [
    '<meta name="robots" content="index, follow">',
    '<meta property="og:title" content="Wrong">',
    '<link rel="canonical" href="https://cogore.com/">',
    '<script type="application/ld+json">{}</script>',
  ])
    assert.match(
      checkSeo([{ file: "s.html", html: shell.replace("</head>", `${tag}</head>`) }]).join("\n"),
      /must not include static live metadata/,
    );
  assert.match(
    checkSeo([
      { file: "s.html", html: shell.replace("</head>", "<title>Wrong</title></head>") },
    ]).join("\n"),
    /one exact request-time title/,
  );
  assert.match(
    checkSeo([{ file: "s.html", html: shell.replace("</body>", "COGORE_SHARE_DATA</body>") }]).join(
      "\n",
    ),
    /Expected one request-time marker/,
  );
  assert.match(
    checkSeo([{ file: "daily/index.html", html: shell.replaceAll("SHARE", "DAILY") }]).join("\n"),
    /canonical/,
  );
});
test("public route contracts retain their exact path", () => {
  for (const route of [
    "/u/{handle}",
    "/u/{handle}/preview.png",
    "/s/{id}",
    "/embed/{id}",
    "/{locale}/s/{id}",
    "/{locale}/embed/{id}",
    "/d/{n}",
    "/{locale}/d/{n}",
  ]) {
    assert.deepEqual(
      checkRoutes(`.route("${route}", axum::routing::get(crate::handlers::shares::html::page))`, [
        { method: "get", path: route, implementation: "implemented" },
      ]),
      [],
    );
  }
});
test("Daily page routes stay distinct from API reads", () => {
  const source =
    '.route("/daily", axum::routing::get(crate::handlers::daily::page)).route("/v1/daily", axum::routing::get(crate::handlers::daily::list))';
  assert.deepEqual(
    checkRoutes(source, [
      { method: "get", path: "/daily", tag: "public-pages", implementation: "implemented" },
      { method: "get", path: "/daily", tag: "game", implementation: "implemented" },
    ]),
    [],
  );
  assert.match(
    checkRoutes('.route("/other", axum::routing::get(crate::handlers::daily::page))', [
      { method: "get", path: "/other", tag: "public-pages", implementation: "implemented" },
    ]).join("\n"),
    /Manifest operation has no route/,
  );
});

test("bundle sizes keep the file order and match a compression one by one", async (t) => {
  const folder = await mkdtemp(path.join(tmpdir(), "cogore-sizes-"));
  t.after(() => rm(folder, { recursive: true }));
  const names = Array.from({ length: 40 }, (_, index) => `${index}.html`);
  const text = (name) => `<p>${name}</p>`.repeat(50 + Number.parseInt(name, 10) * 7);
  await Promise.all(names.map((name) => writeFile(path.join(folder, name), text(name))));
  const sizes = await measureAll(folder, names);
  const brotli = { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } };
  assert.deepEqual(
    sizes.map(({ name, raw, gzip, brotli }) => ({ name, raw, gzip, brotli })),
    names.map((name) => ({
      name,
      raw: Buffer.byteLength(text(name)),
      gzip: gzipSync(text(name), { level: 9 }).length,
      brotli: brotliCompressSync(text(name), brotli).length,
    })),
  );
});
