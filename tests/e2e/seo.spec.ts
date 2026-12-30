import { expect, test } from "@playwright/test";

test("indexed pages expose complete metadata and decodable preview images without JavaScript", async ({
  browser,
  baseURL,
  request,
}) => {
  if (!baseURL) throw new Error("A local test base URL is required.");
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  const page = await context.newPage();
  const preview = await context.newPage();
  try {
    const titles = new Set<string>();
    const descriptions = new Set<string>();
    // Level pages (/l/{id}) are indexable learning pages. The level list itself is in the
    // level sitemap (see crawl.spec.ts), so the map page carries only its breadcrumb.
    for (const [route, expectedSchemas] of [
      ["/", ["ItemList", "VideoGame", "WebApplication", "FAQPage"]],
      ["/map", ["BreadcrumbList"]],
      ["/l/signal-01", ["LearningResource", "BreadcrumbList"]],
      ["/numbers", ["LearningResource", "BreadcrumbList"]],
      ["/about", ["BreadcrumbList"]],
      ["/open-source", ["BreadcrumbList"]],
      ["/pricing", ["WebApplication", "BreadcrumbList"]],
      ["/integrations", ["ItemList", "BreadcrumbList"]],
      ["/privacy", ["BreadcrumbList"]],
      ["/terms", ["BreadcrumbList"]],
      ["/press", ["BreadcrumbList"]],
    ] as const) {
      const response = await page.goto(route);
      expect(response?.status()).toBe(200);
      expect(response?.request().redirectedFrom()).toBeNull();
      await expect(page.locator("html")).toHaveAttribute("lang", "en");
      await expect(page.locator("h1")).toHaveCount(1);
      await expect(page.locator("h1")).toBeVisible();
      const title = await page.title();
      expect(title).toMatch(/ \| Cogore$/);
      expect(titles.has(title)).toBe(false);
      titles.add(title);
      const meta = async (name: string) => {
        const node = page.locator(`head meta[name="${name}"], head meta[property="${name}"]`);
        await expect(node).toHaveCount(1);
        return (await node.getAttribute("content")) ?? "";
      };
      const description = await meta("description");
      expect([...description].length).toBeGreaterThanOrEqual(120);
      expect([...description].length).toBeLessThanOrEqual(155);
      expect(descriptions.has(description)).toBe(false);
      descriptions.add(description);
      if (route === "/")
        expect(description.split(".")[0]).toContain("train a language model on many GPUs");
      expect(await meta("robots")).toBe("index, follow");
      const canonical = `https://cogore.com${route}`;
      await expect(page.locator('head link[rel="canonical"]')).toHaveAttribute("href", canonical);
      expect(await meta("og:title")).toBe(title);
      expect(await meta("og:description")).toBe(description);
      expect(await meta("og:url")).toBe(canonical);
      expect(await meta("og:locale")).toBe("en_US");
      expect(await meta("og:type")).toBe("website");
      expect(await meta("twitter:card")).toBe("summary_large_image");
      const image = await meta("og:image");
      expect(image).toMatch(/^https:\/\/cogore\.com\/og\/pages\/[a-f0-9]{64}\.png$/);
      expect(await meta("og:image:width")).toBe("1200");
      expect(await meta("og:image:height")).toBe("630");
      expect(await meta("og:image:alt")).not.toBe("");
      expect(await meta("twitter:image")).toBe(image);
      expect(await meta("twitter:image:alt")).toBe(await meta("og:image:alt"));
      const png = await request.get(new URL(image).pathname);
      expect(png.status()).toBe(200);
      expect(png.headers()["content-type"]).toContain("image/png");
      expect((await png.body()).subarray(0, 8).toString("hex")).toBe("89504e470d0a1a0a");
      // A direct image document decodes with JavaScript off in every browser.
      // Firefox does not settle Image.decode() promises when page JavaScript is disabled.
      await preview.goto(new URL(image).pathname);
      await expect
        .poll(() =>
          preview
            .locator("img")
            .evaluate((image: HTMLImageElement) => [
              image.complete,
              image.naturalWidth,
              image.naturalHeight,
            ]),
        )
        .toEqual([true, 1200, 630]);
      for (const language of ["en", "x-default"]) {
        const link = page.locator(`head link[rel="alternate"][hreflang="${language}"]`);
        await expect(link).toHaveCount(1);
        await expect(link).toHaveAttribute("href", canonical);
      }
      // Only English pages are published in this build. Do not advertise missing translations.
      await expect(page.locator('head link[rel="alternate"][hreflang]')).toHaveCount(2);
      const schemas = await page
        .locator('head script[type="application/ld+json"]')
        .allTextContents();
      const data = schemas.map((json) => JSON.parse(json) as Record<string, unknown>);
      expect(data.map((entry) => entry["@type"]).sort()).toEqual(
        ["Organization", "WebSite", ...expectedSchemas].sort(),
      );
      expect(data.find((entry) => entry["@type"] === "Organization")).toMatchObject({
        "@id": "https://cogore.com/#organization",
        name: "Cogore",
        url: "https://cogore.com/",
      });
      expect(data.find((entry) => entry["@type"] === "WebSite")).toMatchObject({
        "@id": "https://cogore.com/#website",
        name: "Cogore",
      });
      for (const entry of data) expect(entry["@context"]).toBe("https://schema.org");
      // A breadcrumb ends at the page itself, and each step is a page of the site.
      const crumbs = data.find((entry) => entry["@type"] === "BreadcrumbList");
      if (crumbs) {
        const items = crumbs.itemListElement as { position: number; name: string; item: string }[];
        expect(items.map((item) => item.position)).toEqual(items.map((_, index) => index + 1));
        expect(items.at(-1)?.item).toBe(canonical);
        expect(items[0]?.item).toBe("https://cogore.com/");
      }
      if (route === "/" || route === "/pricing") {
        expect(data.find((entry) => entry["@type"] === "WebApplication")).toMatchObject({
          name: "Cogore",
          isAccessibleForFree: true,
          offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
        });
      }
      if (route === "/") {
        const list = data.find((entry) => entry["@type"] === "ItemList");
        const paths = list?.itemListElement as { position: number; url: string }[];
        expect(paths.length).toBeGreaterThan(0);
        for (const [index, item] of paths.entries()) {
          expect(item.position).toBe(index + 1);
          expect(item.url).toMatch(/^https:\/\/cogore\.com\/paths\/[a-z0-9-]+$/);
          await expect(
            page.locator(`main a[href="${new URL(item.url).pathname}"]`).first(),
          ).toBeVisible();
        }
      }
      const lesson = data.find((entry) => entry["@type"] === "LearningResource");
      if (lesson) {
        expect(lesson.url).toBe(canonical);
        expect(lesson.name).toBe(title.replace(/ \| Cogore$/, ""));
        expect(lesson.description).toBe(description);
        expect(lesson.isAccessibleForFree).toBe(true);
      }
    }
  } finally {
    await context.close();
  }
});

test("tool and account pages stay noindex with a canonical for the same route", async ({
  browser,
  baseURL,
}) => {
  if (!baseURL) throw new Error("A local test base URL is required.");
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  const page = await context.newPage();
  try {
    // Level pages are indexable (see the first test). The play screen, tools and account
    // pages are not. A noindex page never points its canonical to another page.
    for (const route of [
      "/play/signal-01",
      "/sandbox",
      "/boards",
      "/settings",
      "/recover",
      "/signin/link",
    ]) {
      const response = await page.goto(`${route}?next=%2Fmap&source=seo`);
      expect(response?.status()).toBe(200);
      await expect(page.locator('head meta[name="robots"]')).toHaveAttribute(
        "content",
        "noindex, follow",
      );
      await expect(page.locator('head link[rel="canonical"]')).toHaveAttribute(
        "href",
        `https://cogore.com${route}`,
      );
      await expect(page.locator('head meta[name="description"]')).toHaveAttribute("content", /\S/);
      await expect(page.locator("head title")).toHaveCount(1);
    }
  } finally {
    await context.close();
  }
});
