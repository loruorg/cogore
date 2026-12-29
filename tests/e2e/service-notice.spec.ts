import { expect, test } from "@playwright/test";

const text = "Some features could not start";

test("the service notice stays above the bottom bar and closes with a 44 px button", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await page.goto("/play/light-07");
  await expect(page.locator(".play-run")).toBeVisible({ timeout: 60_000 });
  const notice = page.getByRole("alert").filter({ hasText: text });
  await expect(notice).toBeHidden();
  // page-services shows the notice when a service fails to start.
  await page.evaluate(() => {
    for (const element of document.querySelectorAll<HTMLElement>(
      "[data-service-notice], [data-service-reload]",
    ))
      element.hidden = false;
  });
  await expect(notice).toBeVisible();
  const box = await notice.boundingBox();
  const bar = await page.locator(".play-dock").boundingBox();
  if (!box || !bar) throw new Error("The notice or the bar has no box.");
  expect(box.y + box.height).toBeLessThanOrEqual(bar.y);
  expect(box.x).toBeGreaterThanOrEqual(16);
  const close = notice.getByRole("button", { name: "Close notice", exact: true });
  const size = await close.boundingBox();
  expect(size?.width).toBeGreaterThanOrEqual(44);
  expect(size?.height).toBeGreaterThanOrEqual(44);
  await expect(notice.getByRole("button", { name: "Reload", exact: true })).toBeVisible();
  await close.click();
  await expect(notice).toBeHidden();
});

test.describe("with JavaScript off", () => {
  test.use({ javaScriptEnabled: false });
  test("the notice stays hidden and the page stays readable", async ({ page }) => {
    await page.goto("/play/light-07");
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await expect(page.getByText(text)).toBeHidden();
  });
});
