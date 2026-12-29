import { randomUUID } from "node:crypto";
import { expect, test } from "@playwright/test";
import { confirmLinkAge, providerProfile, startEmail } from "./support/auth";
import { expectSavedFirstLevelPass, winFirstLevel } from "./support/d-account";
import { emailLink } from "./support/email-link";

for (const method of ["email link", "GitHub"] as const) {
  test(`${method} pending choice blocks another tab and survives the first tab closing`, async ({
    page,
    context,
  }) => {
    test.setTimeout(60_000);
    const email = `tabs-${randomUUID()}@example.test`;
    await winFirstLevel(page);
    await page.goto("/settings");
    let claims = 0;
    let uploads = 0;
    context.on("request", (request) => {
      if (request.method() !== "POST") return;
      if (request.url().endsWith("/v1/me/progress/claim")) claims++;
      if (request.url().endsWith("/v1/runs")) uploads++;
    });
    if (method === "email link") {
      const signin = await startEmail(page, email);
      await signin.sheet.getByRole("button", { name: "Close", exact: true }).click();
      await page.goto(await emailLink(email));
      await page.getByRole("button", { name: "Sign in", exact: true }).click();
    } else {
      expect(
        (
          await context.request.put(providerProfile, {
            data: {
              id: Date.now() * 1000 + Math.floor(Math.random() * 1000),
              login: `tabs-${randomUUID()}`,
              email,
              verified: true,
            },
          })
        ).ok(),
      ).toBe(true);
      await page.getByRole("button", { name: "Sign in", exact: true }).click();
      await page.getByRole("link", { name: "Continue with GitHub", exact: true }).click();
    }
    await confirmLinkAge(page);
    await expect(
      page.getByRole("dialog", { name: "Keep your progress", exact: true }),
    ).toBeVisible();
    const second = await context.newPage();
    await expectSavedFirstLevelPass(second);
    // Observe a full background retry window after the saved run has loaded.
    await second.waitForTimeout(1000);
    expect({ claims, uploads }).toEqual({ claims: 0, uploads: 0 });
    await page.close();
    await second.goto("/settings");
    await second.getByRole("button", { name: "Finish sign-in", exact: true }).click();
    const choice = second.getByRole("dialog", { name: "Keep your progress", exact: true });
    await expect(choice).toBeVisible();
    await choice.getByRole("button", { name: "Keep this device only", exact: true }).click();
    await expect(second.locator("#account")).toContainText(email);
    await expectSavedFirstLevelPass(second);
    const progress = await (
      await context.request.get("http://localhost:8081/v1/me/progress")
    ).json();
    expect(progress.entries).toEqual([]);
    expect({ claims, uploads }).toEqual({ claims: 0, uploads: 0 });
  });
}

test("an unfinished OAuth return keeps the shared hold after a second tab reads no session", async ({
  page,
  context,
}) => {
  test.setTimeout(60_000);
  const email = `tabs-${randomUUID()}@example.test`;
  await winFirstLevel(page);
  await page.goto("/settings");
  expect(
    (
      await context.request.put(providerProfile, {
        data: {
          id: Date.now() * 1000 + Math.floor(Math.random() * 1000),
          login: `tabs-${randomUUID()}`,
          email,
          verified: true,
        },
      })
    ).ok(),
  ).toBe(true);
  let release: (() => void) | undefined;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  const started = page.waitForRequest((request) => request.url().includes("/v1/auth/github/start"));
  await page.route("**/v1/auth/github/start?*", async (route) => {
    await gate;
    await route.continue();
  });
  let uploads = 0;
  context.on("request", (request) => {
    if (request.method() === "POST" && /\/v1\/(runs|me\/progress\/claim)$/.test(request.url()))
      uploads++;
  });
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  const navigating = page
    .getByRole("link", { name: "Continue with GitHub", exact: true })
    .click({ noWaitAfter: true });
  await started;
  const second = await context.newPage();
  await second.goto("/signin/link#complete");
  await expect(
    second.getByRole("button", { name: "Start sign-in again", exact: true }),
  ).toBeVisible();
  release?.();
  await navigating;
  // A new GitHub account answers the age question on /signin/link first.
  await confirmLinkAge(page);
  const choice = page.getByRole("dialog", { name: "Keep your progress", exact: true });
  await expect(choice).toBeVisible();
  await expectSavedFirstLevelPass(second);
  await second.goto("/settings");
  await expect(second.getByRole("button", { name: "Finish sign-in", exact: true })).toBeVisible();
  await second.waitForTimeout(1000);
  expect(uploads).toBe(0);
  await choice.getByRole("button", { name: "Keep this device only", exact: true }).click();
  await expect(page.locator("#account")).toContainText(email);
  await expect(
    second.getByRole("button", { name: "Finish sign-in", exact: true }),
  ).not.toBeVisible();
  expect(uploads).toBe(0);
});
