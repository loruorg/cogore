import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { closeCoreReport, submitCoreLevel } from "./core-levels";
import { offlineOrigin, waitForSavedPage } from "./offline-origin";

export async function checkCoreOffline(
  context: BrowserContext,
  browserName: string,
  id: string,
  prepare: (page: Page) => Promise<void>,
) {
  const origin = await offlineOrigin();
  const page = await context.newPage();
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  try {
    await page.goto(`${origin.url}/play/${id}`);
    await expect(page.getByRole("region", { name: "Play level", exact: true })).toBeVisible();
    await prepare(page);
    await submitCoreLevel(page, true);
    await closeCoreReport(page);
    await page.evaluate(async () => {
      await navigator.serviceWorker.ready;
      if (!navigator.serviceWorker.controller)
        await new Promise<void>((resolve) =>
          navigator.serviceWorker.addEventListener("controllerchange", () => resolve(), {
            once: true,
          }),
        );
    });
    await waitForSavedPage(page);
    await origin.stop();
    await expect(fetch(origin.url)).rejects.toThrow();
    if (browserName !== "webkit") await context.setOffline(true);
    const response = await page.reload();
    expect(response?.fromServiceWorker()).toBe(true);
    await submitCoreLevel(page, true);
    await page.close();
    // This private guest origin is not an allowed account API origin. WebKit emits
    // its exact CORS transport rejection through pageerror, even when fetch is caught.
    const transport = "/localhost:8081/v1/me due to access control checks.";
    const expected: string[] =
      browserName === "webkit" ? errors.filter((error) => error === transport) : [];
    await test.info().attach(`${id}-offline-transport`, {
      contentType: "application/json",
      body: Buffer.from(
        JSON.stringify({
          origin: origin.url,
          api: "http://localhost:8081/v1/me",
          reason: "access control checks",
          expected,
          errors,
        }),
      ),
    });
    expect(errors.filter((error) => !expected.includes(error))).toEqual([]);
  } finally {
    await context.setOffline(false);
    await page.close();
    await origin.stop();
  }
}
