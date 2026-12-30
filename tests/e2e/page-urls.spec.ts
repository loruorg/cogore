import { expect, test } from "@playwright/test";
import { offlineOrigin } from "./support/offline-origin";

test("static page URLs load without redirects and final slashes keep the query", async ({
  context,
  request,
}) => {
  const routes = [
    "/",
    "/settings",
    "/map",
    "/play/signal-01",
    "/sandbox",
    "/signin/link",
    "/about",
    "/open-source",
    "/privacy",
    "/terms",
    "/press",
  ];
  for (const route of routes) {
    const page = await context.newPage();
    const response = await page.goto(`${route}?source=url-test`, { waitUntil: "domcontentloaded" });
    expect(response?.status()).toBe(200);
    expect(response?.request().redirectedFrom()).toBeNull();
    expect(new URL(page.url()).pathname).toBe(route);
    await expect(page.locator("main")).toBeVisible();
    const links = await page
      .locator("a[href]")
      .evaluateAll((anchors) => anchors.map((anchor) => anchor.getAttribute("href") ?? ""));
    for (const href of links) {
      if (!href.startsWith("/") || href.startsWith("//")) continue;
      const path = new URL(href, "https://cogore.com").pathname;
      expect(path === "/" || !path.endsWith("/"), href).toBe(true);
    }
    await page.close();
  }
  await Promise.all(
    routes.slice(1).flatMap((route) =>
      ["GET", "HEAD"].map(async (method) => {
        const redirect = await request.fetch(`${route}/?next=%2Fmap&value=a%2Bb`, {
          method,
          maxRedirects: 0,
        });
        expect(redirect.status()).toBe(308);
        expect(redirect.headers().location).toBe(`${route}?next=%2Fmap&value=a%2Bb`);
      }),
    ),
  );
});

test("offline page navigation resolves HTML files and excludes live Daily and profile shells", {
  tag: "@fixed-origin",
}, async ({ page }) => {
  const origin = await offlineOrigin();
  try {
    await page.goto(origin.url);
    await page.evaluate(async () => {
      await navigator.serviceWorker.ready;
      if (!navigator.serviceWorker.controller) {
        await new Promise<void>((resolve) =>
          navigator.serviceWorker.addEventListener("controllerchange", () => resolve(), {
            once: true,
          }),
        );
      }
    });
    // Each page that is opened is saved with its code.
    for (const route of ["/settings", "/map", "/play/signal-01"]) {
      await page.goto(origin.url + route, { waitUntil: "networkidle" });
      await expect
        .poll(() =>
          page.evaluate(async () => {
            const saved = await caches.match(location.pathname, { ignoreVary: true });
            return saved?.headers.has("x-cogore-complete") ?? false;
          }),
        )
        .toBe(true);
    }
    const cached = await page.evaluate(async () => {
      const urls: string[] = [];
      for (const name of await caches.keys()) {
        if (!["cogore-kept-pages", "cogore-pages", "cogore-opened-pages"].includes(name)) continue;
        const cache = await caches.open(name);
        urls.push(...(await cache.keys()).map((request) => new URL(request.url).pathname));
      }
      return urls;
    });
    expect(cached).toContain("/");
    expect(cached).toContain("/settings");
    expect(cached).toContain("/map");
    expect(cached).toContain("/play/signal-01");
    for (const route of ["/daily", "/daily.html", "/u", "/u.html"])
      expect(cached).not.toContain(route);
    await page.goto(`${origin.url}/settings/?next=%2Fmap&value=a%2Bb`);
    expect(new URL(page.url()).pathname).toBe("/settings");
    expect(new URL(page.url()).search).toBe("?next=%2Fmap&value=a%2Bb");
    await origin.stop();
    for (const [route, title] of [
      ["/settings", "Settings"],
      ["/map", "Levels"],
      ["/play/signal-01", "Overloaded database"],
    ] as const) {
      const response = await page.goto(origin.url + route);
      expect(response?.status()).toBe(200);
      expect(new URL(page.url()).pathname).toBe(route);
      await expect(page.getByRole("heading", { name: title, exact: true })).toBeVisible();
      await page.goto(`${origin.url}${route}/`);
      expect(new URL(page.url()).pathname).toBe(route);
      await expect(page.getByRole("heading", { name: title, exact: true })).toBeVisible();
    }
  } finally {
    await origin.stop();
  }
});
