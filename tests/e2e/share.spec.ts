import { readFileSync } from "node:fs";
import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { ModuleKind, ScriptTarget, transpileModule } from "typescript";
import { cardPixelDifference } from "./support/card-pixels";
import { prepareShare, reportShare } from "./support/share";

for (const mode of ["files", "text", "clipboard"] as const) {
  test(`share uses ${mode} with checked text and an immutable link`, async ({ page }) => {
    test.setTimeout(60_000);
    await page.addInitScript((mode) => {
      const target = window as unknown as Window & { shareCalls: unknown[]; copied: string[] };
      target.shareCalls = [];
      target.copied = [];
      Object.defineProperty(navigator, "share", {
        configurable: true,
        value:
          mode === "clipboard"
            ? undefined
            : async (data: ShareData) => {
                target.shareCalls.push({
                  title: data.title,
                  text: data.text,
                  url: data.url,
                  files: data.files?.map((file) => ({
                    name: file.name,
                    type: file.type,
                    size: file.size,
                  })),
                });
              },
      });
      Object.defineProperty(navigator, "canShare", {
        configurable: true,
        value: () => mode === "files",
      });
      Object.defineProperty(navigator, "clipboard", {
        configurable: true,
        value: {
          writeText: async (text: string) => {
            target.copied.push(text);
          },
        },
      });
    }, mode);
    const { sheet, url } = await prepareShare(page);
    await expect(sheet.locator(".share-card")).toBeVisible();
    await expect(sheet.locator(".share-card svg")).toBeVisible();
    // The image request is real. Wait for the ready action after the bounded image fetch.
    await expect(sheet.getByRole("button", { name: "Close", exact: true })).toBeEnabled();
    await sheet
      .getByRole("button", {
        name:
          mode === "clipboard"
            ? "Copy share text"
            : mode === "files"
              ? "Share image and result"
              : "Share text and link",
        exact: true,
      })
      .click();
    await expect(sheet.getByRole("status")).toHaveText(
      mode === "clipboard" ? "Share text copied." : "Shared.",
    );
    const calls = await page.evaluate(() => ({
      calls: (
        window as unknown as Window & {
          shareCalls: Array<{
            text: string;
            url: string;
            files?: Array<{ type: string; size: number }>;
          }>;
        }
      ).shareCalls,
      copied: (window as unknown as Window & { copied: string[] }).copied,
    }));
    const text = mode === "clipboard" ? calls.copied[0] : calls.calls[0]?.text;
    expect(text).toContain("I passed");
    expect(text).toContain("USD/mo");
    expect(text).toContain("p99");
    expect(text).toContain(new URL(url).pathname);
    if (mode !== "clipboard") expect(calls.calls[0]?.url).toBe(url);
    if (mode === "files") {
      expect(calls.calls[0]?.files?.[0]?.type).toBe("image/png");
      expect(calls.calls[0]?.files?.[0]?.size).toBeGreaterThan(1000);
    }
    if (mode === "text") expect(calls.calls[0]?.files).toBeUndefined();
    expect((await new AxeBuilder({ page }).include(".share-sheet").analyze()).violations).toEqual(
      [],
    );
    await sheet.getByRole("button", { name: "Close", exact: true }).click();
    await expect(reportShare(page)).toBeFocused();
  });
}

test("public share HTML works without JavaScript, then opens a gated read-only board and embed", async ({
  page,
  browser,
  context,
}) => {
  test.setTimeout(60_000);
  const { url } = await prepareShare(page, true);
  const plain = await browser.newContext({ javaScriptEnabled: false });
  const noScript = await plain.newPage();
  await noScript.goto(url);
  await expect(noScript.locator('meta[name="robots"]')).toHaveAttribute("content", "index, follow");
  await expect(noScript.locator('link[rel="canonical"]')).toHaveAttribute("href", url);
  await expect(noScript.locator('meta[property="og:url"]')).toHaveAttribute("content", url);
  await expect(noScript.locator("h1")).toBeVisible();
  await expect(noScript.getByRole("link", { name: "Play this level" })).toHaveAttribute(
    "href",
    new URL("/play/signal-01", url).href,
  );
  // The server HTML draws the given board once.
  expect(await noScript.locator("#share-initial svg").count()).toBe(1);
  const html = await noScript.content();
  expect(html).not.toContain('"snapshot":');
  expect(html).not.toContain('"report":');
  expect(html).not.toContain("cache.redis");
  await plain.close();
  const response = await context.request.get(url);
  expect(response.status()).toBe(200);
  expect(response.headers()["content-security-policy"]).toContain("frame-ancestors 'self'");
  await page.goto(url);
  await expect(page.getByRole("button", { name: "Run given board" })).toBeVisible();
  await expect(
    page.getByText("Pass this level with a signed-in account", { exact: false }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Run given board" }).click();
  await expect(page.getByRole("status")).toContainText("Given board: failed");
  const oembed = await context.request.get(
    `http://localhost:8081/v1/oembed?url=${encodeURIComponent(url)}&format=json`,
  );
  expect(oembed.status()).toBe(200);
  const data = await oembed.json();
  expect(data.html).toContain("<iframe");
  const embedUrl = url.replace("/s/", "/embed/");
  const embedHead = await context.request.head(embedUrl);
  expect(embedHead.status()).toBe(200);
  expect(await embedHead.body()).toHaveLength(0);
  expect(embedHead.headers()["cache-control"]).toBe("private, no-store");
  await page.goto(embedUrl);
  await expect(page.locator('meta[name="robots"]')).toHaveAttribute("content", "noindex, follow");
  await expect(page.locator('link[rel="canonical"]')).toHaveAttribute("href", embedUrl);
  await expect(page.locator('meta[property="og:url"]')).toHaveAttribute("content", embedUrl);
  await expect(page.getByRole("link", { name: "Open in Cogore" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Run given board" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Remix on this device" })).toHaveCount(0);
  // Exercise the real iframe under a different local origin, not only the direct embed route.
  const outer = await context.newPage();
  const outerUrl = new URL(url);
  outerUrl.hostname = "127.0.0.1";
  outerUrl.pathname = "/boards";
  await outer.goto(outerUrl.href);
  await outer.evaluate(
    (source) => {
      const frame = document.createElement("iframe");
      frame.title = "Shared Cogore board";
      frame.src = source;
      frame.width = "360";
      frame.height = "600";
      document.querySelector("main")?.replaceChildren(frame);
    },
    url.replace("/s/", "/embed/"),
  );
  const embedded = outer.frameLocator('iframe[title="Shared Cogore board"]');
  await expect(embedded.getByRole("button", { name: "Run given board" })).toBeVisible();
  await embedded.getByRole("button", { name: "Run given board" }).click();
  await expect(embedded.getByRole("status")).toContainText("Given board: failed");
  await expect(embedded.getByRole("link", { name: "Open in Cogore" })).toHaveAttribute(
    "target",
    "_blank",
  );
  await expect(embedded.getByRole("button", { name: "Remix on this device" })).toHaveCount(0);
  await outer.close();
});

test("unlisted shares stay out of oEmbed and a cancelled system share does not copy", async ({
  page,
  context,
  browserName,
}) => {
  test.setTimeout(60_000);
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "share", {
      configurable: true,
      value: async () => {
        throw new DOMException("Cancelled", "AbortError");
      },
    });
    Object.defineProperty(navigator, "canShare", { configurable: true, value: () => false });
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: {
        writeText: async () => {
          throw Error("Unexpected clipboard write");
        },
      },
    });
  });
  const { sheet, url } = await prepareShare(page);
  await sheet.getByRole("button", { name: "Share text and link" }).click();
  // An empty note is display: none, so read it by its role attribute.
  await expect(sheet.locator('[role="status"]')).toHaveText("");
  await expect(sheet.getByRole("alert")).toHaveCount(0);
  expect(
    (
      await context.request.get(`http://localhost:8081/v1/oembed?url=${encodeURIComponent(url)}`)
    ).status(),
  ).toBe(404);
  const html = await context.request.get(url);
  expect(await html.text()).toContain("noindex, follow");
  const unlisted = await context.newPage();
  await unlisted.goto(url);
  await expect(unlisted.locator('meta[name="robots"]')).toHaveAttribute(
    "content",
    "noindex, follow",
  );
  await expect(unlisted.locator('link[rel="canonical"]')).toHaveAttribute("href", url);
  await expect(unlisted.locator('meta[property="og:url"]')).toHaveAttribute("content", url);
  await unlisted.goto(url.replace("/s/", "/en/s/"));
  await expect(unlisted.locator('link[rel="canonical"]')).toHaveAttribute(
    "href",
    url.replace("/s/", "/en/s/"),
  );
  await unlisted.close();
  expect((await context.request.get(url.replace("/s/", "/embed/"))).status()).toBe(404);
  try {
    const denied = await page.goto(url.replace("/s/", "/embed/"));
    expect(denied?.status()).toBe(404);
  } catch (cause) {
    // Firefox displays its own error document for this real 404 response.
    expect(browserName).toBe("firefox");
    expect(String(cause)).toContain("NS_ERROR_NET_ERROR_RESPONSE");
    await expect(page.getByText("404 Not Found", { exact: false })).toBeVisible();
  }
  await expect(page.getByRole("button", { name: "Run given board" })).toHaveCount(0);
});

test("outlined card preview matches the saved PNG and downloads locally", async ({
  page,
  context,
}) => {
  test.setTimeout(60_000);
  const { sheet, url } = await prepareShare(page, true);
  await expect(sheet.locator(".share-card svg")).toBeVisible();
  await expect(sheet.getByRole("button", { name: "Save image" })).toBeEnabled();
  const share = await (
    await context.request.get(
      `http://localhost:8081/v1/shares/${new URL(url).pathname.split("/").at(-1)}`,
    )
  ).json();
  const difference = await cardPixelDifference(
    page,
    `http://localhost:8081/v1/shares/${share.id}/preview.svg`,
    share.ogUrl,
  );
  expect(difference).toBeLessThanOrEqual(0.02);
  const download = page.waitForEvent("download");
  await sheet.getByRole("button", { name: "Save image" }).click();
  expect((await download).suggestedFilename()).toBe("cogore-result.png");
});

test("bundled Latin, Cyrillic and CJK outlines match both card themes without font requests", async ({
  page,
}, info) => {
  // Twelve card renders and pixel checks.
  test.setTimeout(90_000);
  await page.goto("/");
  const fontRequests: string[] = [];
  page.on("request", (request) => {
    if (request.resourceType() === "font") fontRequests.push(request.url());
  });
  const results: Record<string, number> = {};
  for (const locale of ["en", "de", "ru", "ja", "zh", "ko"])
    for (const theme of ["oxblood", "white-mask"]) {
      const base = `/__test/share-card/${locale}-${theme}`;
      results[`${locale}-${theme}`] = await cardPixelDifference(page, `${base}.svg`, `${base}.png`);
      expect(results[`${locale}-${theme}`]).toBeLessThanOrEqual(0.02);
    }
  expect(fontRequests).toEqual([]);
  await info.attach("card-pixel-differences", {
    body: JSON.stringify(results, null, 2),
    contentType: "application/json",
  });
});

for (const theme of ["dark", "light"] as const)
  test(`share sheet fits the ${theme} viewport with keyboard access`, async ({ page }, info) => {
    test.setTimeout(60_000);
    await page.emulateMedia({ colorScheme: theme });
    const { sheet } = await prepareShare(page);
    await expect(sheet.locator(".share-card svg")).toBeVisible();
    await expect(sheet.getByRole("button", { name: "Close", exact: true })).toBeEnabled();
    const bounds = await sheet.boundingBox(),
      viewport = page.viewportSize();
    if (!bounds || !viewport) throw Error("The share sheet has no visible bounds.");
    expect(bounds.x).toBeGreaterThanOrEqual(0);
    expect(bounds.x + bounds.width).toBeLessThanOrEqual(viewport.width + 1);
    expect(bounds.y).toBeGreaterThanOrEqual(0);
    expect(bounds.y + bounds.height).toBeLessThanOrEqual(viewport.height + 1);
    if (viewport.width > 600)
      expect(
        Math.abs(
          bounds.x +
            bounds.width / 2 -
            (await page.evaluate(() => document.body.getBoundingClientRect().width)) / 2,
        ),
      ).toBeLessThanOrEqual(2);
    else expect(Math.abs(bounds.y + bounds.height - viewport.height)).toBeLessThanOrEqual(2);
    expect((await new AxeBuilder({ page }).include(".share-sheet").analyze()).violations).toEqual(
      [],
    );
    await page.screenshot({ path: info.outputPath(`share-${theme}.png`) });
    await page.keyboard.press("Escape");
    await expect(sheet).not.toBeVisible();
    await expect(reportShare(page)).toBeFocused();
  });

test("preview accepts generated outlines and rejects external or active SVG forms", async ({
  page,
}) => {
  const source = transpileModule(readFileSync("packages/share/src/preview.ts", "utf8"), {
    compilerOptions: { module: ModuleKind.ESNext, target: ScriptTarget.ES2022 },
  }).outputText.replace("export function checkedPreview", "function checkedPreview");
  const generated = readFileSync(".local/share-preview-proof/ja-oxblood.svg", "utf8");
  await page.goto("about:blank");
  const result = await page.evaluate(
    ({ source, generated }) => {
      // Run the exact package source with the browser XML parser, without app or provider fixtures.
      const check = new Function(`${source}; return checkedPreview;`)() as (svg: string) => string;
      const wrap = (body: string, attrs = "") =>
        `<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" ${attrs}>${body}</svg>`;
      const attacks = [
        wrap('<path fill="URL(https://example.invalid/p.svg#x)" d="M0 0"/>'),
        wrap('<path fill="u&#x72;l(https://example.invalid/p.svg#x)" d="M0 0"/>'),
        wrap('<path fill="u\\72 l(https://example.invalid/p.svg#x)" d="M0 0"/>'),
        wrap(
          '<defs><clipPath id="safe"><path d="M0 0"/></clipPath></defs><g clip-path="url(#safe)"/>',
          'xml:base="https://example.invalid/"',
        ),
        wrap('<path style="fill:red" d="M0 0"/>'),
        wrap('<path onload="alert(1)" d="M0 0"/>'),
        wrap('<use href="https://example.invalid/x"/>'),
        wrap('<g clip-path="url(#absent)"/>'),
        wrap('<defs><clipPath id="a"/><clipPath id="a"/></defs>'),
        wrap("<foreignObject/>"),
        `<!DOCTYPE svg [<!ENTITY p SYSTEM "https://example.invalid/">]>${wrap("&p;")}`,
      ];
      return {
        valid: check(generated).includes("<path"),
        rejected: attacks.map((svg) => {
          try {
            check(svg);
            return false;
          } catch {
            return true;
          }
        }),
      };
    },
    { source, generated },
  );
  expect(result.valid).toBe(true);
  expect(result.rejected).toEqual(Array(11).fill(true));
});

test.describe("preview replacement", () => {
  // The injected response must reach Playwright routing instead of a service worker.
  test.use({ serviceWorkers: "block" });
  test("a changed preview keeps the original immutable PNG for preview and local download", async ({
    page,
  }, info) => {
    test.setTimeout(60_000);
    let expectedImage = "";
    await page.route("**/v1/shares/*/preview.svg?*", async (route) => {
      expectedImage = new URL(route.request().url()).searchParams.get("image") ?? "";
      // The HTTP integration test drives a real replacement job. This checks its 404 UI path.
      await route.fulfill({
        status: 404,
        contentType: "application/problem+json",
        body: '{"status":404}',
      });
    });
    const { sheet } = await prepareShare(page);
    await expect(sheet.getByRole("button", { name: "Save image" })).toBeEnabled();
    expect(expectedImage).toMatch(/\/og\//);
    await expect(sheet.locator("img.share-card")).toHaveAttribute("src", expectedImage);
    await expect(sheet.locator(".share-card svg")).toHaveCount(0);
    const png = await page.request.get(expectedImage);
    expect(png.status()).toBe(200);
    const download = page.waitForEvent("download");
    await sheet.getByRole("button", { name: "Save image" }).click();
    const saved = await download;
    const file = info.outputPath("fallback.png");
    await saved.saveAs(file);
    expect(readFileSync(file)).toEqual(await png.body());
    await expect(sheet.getByRole("status")).toHaveText("Image download started.");
  });
});
