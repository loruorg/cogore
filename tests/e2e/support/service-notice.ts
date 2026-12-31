import type { Page } from "@playwright/test";

// With service workers blocked, offline play cannot start and the page shows its service
// notice. On phones that notice covers board controls: close it when it is in the way.
export async function closeServiceNotice(page: Page) {
  await page.addLocatorHandler(page.locator("[data-service-notice]:not([hidden])"), (notice) =>
    notice.getByRole("button", { name: "Close notice", exact: true }).click(),
  );
}
