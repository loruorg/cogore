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
  // One sitemap per locale and page type: the comparison (/vs) and concept (/learn) pages,
  // the level pages, the numbers page and the site pages.
  expect(groups).toEqual([
    "https://cogore.com/sitemap-en-comparison.xml",
    "https://cogore.com/sitemap-en-concept.xml",
    "https://cogore.com/sitemap-en-level.xml",
    "https://cogore.com/sitemap-en-numbers.xml",
    "https://cogore.com/sitemap-en-site.xml",
  ]);
  const pages: string[] = [];
  const read: string[] = [];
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
      expect(pages).not.toContain(url.pathname);
      pages.push(url.pathname);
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
      // A sitemap page answers 200 with no redirect, is indexable and is its own canonical.
      const pageResponse = await request.get(url.pathname, { maxRedirects: 0 });
      expect(pageResponse.status(), url.pathname).toBe(200);
      const head = await page.evaluate(
        (html) => {
          const document = new DOMParser().parseFromString(html, "text/html");
          return {
            robots: document.querySelector('meta[name="robots"]')?.getAttribute("content"),
            canonical: document.querySelector('link[rel="canonical"]')?.getAttribute("href"),
          };
        },
        await pageResponse.text(),
      );
      expect(head, url.pathname).toEqual({ robots: "index, follow", canonical: href });
    }
  }
  // The site pages, the numbers page and the level page (/l/{id}) of every level the
  // level map lists. Play screens are noindex and never in a sitemap.
  const map = await (await request.get("/map")).text();
  // The three-stage core bosses (boss-*) are map rows too, but they have no level page.
  const levels = [...map.matchAll(/data-level="([^"]+)"/g)]
    .map((match) => match[1] ?? "")
    .filter((id) => !id.startsWith("boss-"))
    .map((id) => `/l/${id}`);
  expect(levels.length).toBeGreaterThan(0);
  expect(new Set(levels).size).toBe(levels.length);
  const site = ["/", "/map", "/about", "/open-source", "/press", "/privacy", "/terms", "/numbers"];
  expect(read.filter((path) => path.startsWith("/learn/")).length).toBeGreaterThan(0);
  expect(read.filter((path) => path.startsWith("/vs/")).length).toBeGreaterThan(0);
  expect(pages.filter((path) => !read.includes(path)).sort()).toEqual([...site, ...levels].sort());
  expect(pages.some((path) => path.startsWith("/play/"))).toBe(false);
  expect((await request.get("/sitemap-fr-site.xml")).status()).toBe(404);
});
