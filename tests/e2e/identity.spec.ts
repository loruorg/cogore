import { randomUUID } from "node:crypto";
import { expect, type Page, test } from "@playwright/test";
import { emailCode, enterCode, providerProfile, startEmail } from "./support/auth";

async function verifyChange(page: Page, email: string) {
  const proof = page.getByRole("dialog", { name: "Verify this change", exact: true });
  const after = Date.now();
  await proof.getByRole("button", { name: "Send code", exact: true }).click();
  await proof.getByRole("textbox", { name: "Six-digit code" }).fill(await emailCode(email, after));
  await proof.getByRole("button", { name: "Verify", exact: true }).click();
  await expect(proof).not.toBeVisible();
}

test("email change rotates the session; GitHub connects to the same account and disconnects", async ({
  page,
  context,
}) => {
  test.setTimeout(60_000);
  const email = `identity-${randomUUID()}@example.test`,
    next = `identity-${randomUUID()}@example.test`;
  await page.goto("/settings");
  const first = await startEmail(page, email);
  await enterCode(page, first.code);
  await expect(first.sheet).not.toBeVisible();
  const handle = await page.locator("#account strong").textContent();
  const oldSession = (await context.cookies()).find((cookie) => cookie.name === "cg_session");
  await page.getByRole("button", { name: "Change email", exact: true }).click();
  await verifyChange(page, email);
  const sheet = page.getByRole("dialog", { name: "Change email", exact: true });
  await sheet.getByRole("textbox", { name: "New email", exact: true }).fill(next);
  const after = Date.now();
  await sheet.getByRole("button", { name: "Send code", exact: true }).click();
  await sheet.getByRole("textbox", { name: "Six-digit code" }).fill(await emailCode(next, after));
  await sheet.getByRole("button", { name: "Save email", exact: true }).click();
  await expect(sheet).not.toBeVisible();
  await expect(page.locator("#account")).toContainText(next);
  await expect(page.locator("#account strong")).toHaveText(handle ?? "");
  expect((await context.cookies()).find((cookie) => cookie.name === "cg_session")?.value).not.toBe(
    oldSession?.value,
  );
  const rejected = await context.request.get("http://localhost:8081/v1/me", {
    headers: { Cookie: `cg_session=${oldSession?.value}` },
  });
  expect(rejected.status()).toBe(401);

  const profile = `github-${randomUUID()}`;
  const configured = await context.request.put(providerProfile, {
    data: {
      id: Date.now() * 1000 + Math.floor(Math.random() * 1000),
      login: profile,
      email: next,
      verified: true,
    },
  });
  expect(configured.ok()).toBe(true);
  await page.getByRole("button", { name: "Connect GitHub", exact: true }).click();
  await verifyChange(page, next);
  await expect(page.getByText(`Connected as ${profile}.`, { exact: true })).toBeVisible();
  await expect(page.locator("#account strong")).toHaveText(handle ?? "");
  await page.getByRole("button", { name: "Disconnect GitHub", exact: true }).click();
  await verifyChange(page, next);
  await expect(page.getByText("No GitHub account is connected.", { exact: true })).toBeVisible();
  await expect(page.getByRole("status", { name: "Sign-in methods status" })).toHaveText(
    "GitHub disconnected.",
  );
  await page.reload();
  await expect(page.locator("#account")).toContainText(next);
  await expect(page.locator("#account strong")).toHaveText(handle ?? "");
});

test("account deletion needs proof and a new sign-in cancels the grace period", async ({
  page,
}) => {
  test.setTimeout(45_000);
  const email = `delete-${randomUUID()}@example.test`;
  await page.goto("/settings");
  const first = await startEmail(page, email);
  await enterCode(page, first.code);
  await expect(first.sheet).not.toBeVisible();
  await page.getByRole("button", { name: "Delete account", exact: true }).click();
  // The privacy section asks once in place, then opens the sign-in proof.
  await page.getByRole("button", { name: "Yes, delete", exact: true }).click();
  const sheet = page.getByRole("dialog", { name: "Delete account", exact: true });
  await expect(sheet).toContainText("seven days");
  const after = Date.now();
  await sheet.getByRole("button", { name: "Send code", exact: true }).click();
  await sheet.getByRole("textbox", { name: "Six-digit code" }).fill(await emailCode(email, after));
  await sheet.getByRole("button", { name: "Confirm deletion", exact: true }).click();
  await expect(sheet).not.toBeVisible();
  await expect(page.locator("#account").getByRole("alert")).toContainText(
    "Account deletion is set",
  );
  await page.locator("#account").getByRole("button", { name: "Sign out", exact: true }).click();
  const second = await startEmail(page, email);
  await second.sheet.getByRole("textbox", { name: "Six-digit code" }).fill(second.code);
  await expect(second.sheet).not.toBeVisible();
  await expect(page.locator("#account")).toContainText(email);
  await expect(page.locator("#account").getByRole("alert")).toHaveCount(0);
  await page.reload();
  await expect(page.locator("#account")).toContainText(email);
  await expect(page.locator("#account").getByRole("alert")).toHaveCount(0);
});
