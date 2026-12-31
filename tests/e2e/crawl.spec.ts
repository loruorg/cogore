import { readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { expect, test } from "@playwright/test";

test("robots and sitemap files list every currently built indexable page exactly once", async ({
  request,
  page,
}) => {
  test.setTimeout(240_000);
  const robots = await request.get("/robots.txt", { maxRedirects: 0 });
  expect(robots.status()).toBe(200);
  expect(robots.headers()["content-type"]).toContain("text/plain");
  expect(await robots.text()).toContain("User-agent: *\nAllow: /\n");
  expect(await robots.text()).toContain("Sitemap: https://cogore.com/sitemap.xml");
  const index = await request.get("/sitemap.xml", { maxRedirects: 0 });
  expect(index.status()).toBe(200);
  expect(index.headers()["content-type"]).toContain("xml");
  expect(
    await page.evaluate(
      (xml) => {
        const document = new DOMParser().parseFromString(xml, "application/xml");
        return (
          !document.querySelector("parsererror") &&
          document.documentElement.localName === "sitemapindex"
        );
      },
      await index.text(),
    ),
  ).toBe(true);
  const groups = [...(await index.text()).matchAll(/<loc>([^<]+)<\/loc>/g)].map(
    (match) => match[1] ?? "",
  );
  // The index is a list of page types. Compare its contents with the built HTML below.
  expect(groups).toEqual(
    ["blog", "code", "comparison", "concept", "guide", "level", "numbers", "site", "study"].map(
      (type) => `https://cogore.com/sitemap-en-${type}.xml`,
    ),
  );
  const pages = new Set<string>();
  const read: string[] = [];
  const levels: string[] = [];
  const site: string[] = [];
  for (const group of groups) {
    const response = await request.get(new URL(group).pathname, { maxRedirects: 0 });
    expect(response.status()).toBe(200);
    expect(response.headers()["content-type"]).toContain("xml");
    const xml = await response.text();
    expect(
      await page.evaluate((xml) => {
        const document = new DOMParser().parseFromString(xml, "application/xml");
        return (
          !document.querySelector("parsererror") && document.documentElement.localName === "urlset"
        );
      }, xml),
    ).toBe(true);
    expect(xml).toContain('<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">');
    for (const match of xml.matchAll(/<loc>([^<]+)<\/loc>/g)) {
      const href = match[1];
      if (!href) throw new Error("A sitemap entry needs a URL.");
      const url = new URL(href);
      expect(url.origin).toBe("https://cogore.com");
      expect(url.search + url.hash).toBe("");
      expect(pages.has(url.pathname), url.pathname).toBe(false);
      pages.add(url.pathname);
      if (group.endsWith("-level.xml")) levels.push(url.pathname);
      if (group.endsWith("-site.xml")) site.push(url.pathname);
      // The read pages: each comparison is a /vs page and each concept a /learn page.
      const prefix = group.endsWith("-comparison.xml")
        ? "/vs/"
        : group.endsWith("-concept.xml")
          ? "/learn/"
          : undefined;
      if (prefix) {
        // The index page (/learn, /vs) or one page under it.
        expect(
          url.pathname === prefix.slice(0, -1) || url.pathname.startsWith(prefix),
          url.pathname,
        ).toBe(true);
        read.push(url.pathname);
      }
    }
  }
  // Read the built files independently. A missing sitemap entry has no URL to request.
  const dist = path.resolve(
    process.env.WEB_DIST_PATH ?? process.env.COGORE_WEB_OUT_DIR ?? "apps/web/dist",
  );
  const indexed: string[] = [];
  for (const file of await readdir(dist, { recursive: true })) {
    if (!file.endsWith(".html")) continue;
    const html = await readFile(path.join(dist, file), "utf8");
    if (/<meta\s+name="robots"\s+content="index, follow"/i.test(html))
      indexed.push(file === "index.html" ? "/" : `/${file.slice(0, -5).split(path.sep).join("/")}`);
  }
  expect([...pages].sort()).toEqual(indexed.sort());
  // Parse each response in its browser. Keep the HTML out of the automation protocol.
  await page.goto("/robots.txt");
  const failures = await page.evaluate(
    async (routes) => {
      const work = routes.values();
      const errors: string[] = [];
      await Promise.all(
        Array.from({ length: 6 }, async () => {
          for (const route of work) {
            const response = await fetch(route, { redirect: "manual" });
            const html = await response.text();
            const end = html.indexOf("</head>");
            const doc = new DOMParser().parseFromString(
              end < 0 ? html : html.slice(0, end + 7),
              "text/html",
            );
            const robots = doc.querySelector('meta[name="robots"]')?.getAttribute("content");
            const canonical = doc.querySelector('link[rel="canonical"]')?.getAttribute("href");
            if (
              response.status !== 200 ||
              robots !== "index, follow" ||
              canonical !== `https://cogore.com${route}`
            )
              errors.push([route, response.status, robots, canonical].join(" "));
          }
        }),
      );
      return errors;
    },
    [...pages],
  );
  expect(failures).toEqual([]);
  // The site pages, the numbers page and the level page (/l/{id}) of every level the
  // level map lists. Play screens are noindex and never in a sitemap.
  const map = await (await request.get("/map")).text();
  // The three-stage core bosses (boss-*) are map rows too, but they have no level page.
  const listed = [...map.matchAll(/data-level="([^"]+)"/g)]
    .map((match) => match[1] ?? "")
    .filter((id) => !id.startsWith("boss-"))
    .map((id) => `/l/${id}`);
  expect(listed.length).toBeGreaterThan(0);
  expect(levels.sort()).toEqual(listed.sort());
  await page.goto("/tools");
  const calculators = await page
    .locator("main .learn-index-list a")
    .evaluateAll((links) =>
      links.map((link) => new URL((link as HTMLAnchorElement).href).pathname),
    );
  expect(calculators.length).toBeGreaterThan(0);
  for (const path of calculators) expect(path).toMatch(/^\/tools\/[a-z0-9-]+$/);
  expect(site.sort()).toEqual([
    "/",
    "/about",
    "/code",
    "/courses",
    "/estimate",
    "/glossary",
    "/labs",
    "/lessons",
    "/map",
    "/open-source",
    "/paths",
    "/press",
    "/pricing",
    "/privacy",
    "/run",
    "/terms",
    "/tools",
    ...calculators.sort(),
    "/train",
    "/vs",
  ]);
  expect(pages.has("/integrations")).toBe(true);
  expect(pages.has("/decks")).toBe(true);
  expect(pages.has("/numbers")).toBe(true);
  expect(read.filter((path) => path.startsWith("/learn/")).length).toBeGreaterThan(0);
  expect(read.filter((path) => path.startsWith("/vs/")).length).toBeGreaterThan(0);
  expect([...pages].some((path) => path.startsWith("/play/"))).toBe(false);
  expect((await request.get("/sitemap-fr-site.xml")).status()).toBe(404);
});
