import { randomUUID } from "node:crypto";
import { expect, test } from "@playwright/test";
import { finishEmailSignIn, startEmail } from "./support/auth";
import { prepareShare } from "./support/share";

// The offline refresh must reach Playwright network routing in every browser.
test.use({ serviceWorkers: "block" });

test("an account owns its share design while a new visitor gets only the given board", async ({
  page,
  browser,
  context,
}) => {
  test.setTimeout(90_000);
  const email = `share-${randomUUID()}@example.test`;
  await page.goto("/settings");
  const signin = await startEmail(page, email);
  await finishEmailSignIn(page, signin.code);
  const { url } = await prepareShare(page, true);
  const id = new URL(url).pathname.split("/").at(-1);
  const owner = await (await context.request.get(`http://localhost:8081/v1/shares/${id}`)).json();
  expect(owner.payload.designAccess).toBe("available");
  expect(
    owner.payload.snapshot.parts.some((part: { type: string }) => part.type === "cache.redis"),
  ).toBe(true);
  await page.goto(url);
  await expect(page.getByRole("button", { name: "Run shared design" })).toBeVisible();
  await page.getByRole("button", { name: "Run shared design" }).click();
  await expect(page.getByRole("status")).toContainText("Shared design: passed");
  const guest = await browser.newContext();
  const visitor = await guest.newPage();
  await visitor.goto(url);
  await expect(visitor.getByRole("button", { name: "Run given board" })).toBeVisible();
  await expect(visitor.getByRole("button", { name: "Remix on this device" })).toHaveCount(0);
  const hidden = await (await guest.request.get(`http://localhost:8081/v1/shares/${id}`)).json();
  expect(hidden.payload.snapshot).toBeNull();
  expect(hidden.payload.report).toBeNull();
  expect(hidden.result).toEqual(owner.result);
  await guest.close();
  await page.getByRole("button", { name: "Remix on this device" }).click();
  await expect(page).toHaveURL(/\/sandbox#[A-Za-z0-9]{12}$/);
  await expect(page.getByRole("heading", { name: `Remix: ${owner.title}` })).toBeVisible();
  await page.goto(url);
  await expect(page.getByRole("button", { name: "Run shared design" })).toBeVisible();
  let deniedRefresh = 0;
  await page.route(`**/v1/shares/${id}`, async (route) => {
    deniedRefresh++;
    await route.abort("internetdisconnected");
  });
  const settings = await context.newPage();
  await settings.goto("/settings");
  await settings.getByRole("button", { name: "Sign out", exact: true }).first().click();
  await expect.poll(() => deniedRefresh).toBeGreaterThan(0);
  await expect(page.locator('.share-page[role="alert"]')).toContainText(
    "This share is unavailable",
  );
  await expect(page.getByRole("button", { name: "Run shared design" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Remix on this device" })).toHaveCount(0);
  await expect(page.locator(".share-board canvas")).toHaveCount(0);
  await expect(page.locator("#share-initial")).toBeHidden();
  await settings.close();
});
