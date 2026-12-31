import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, test } from "@playwright/test";
import { emailCode, enterCode, startEmail, totp, verifyEmailChange } from "./support/auth";
import { makeRecoveryReady, recoveryCancelLink } from "./support/recovery";

async function requestRecovery(page: Page, withFactor = false) {
  const email = `recover-${randomUUID()}@example.test`;
  await page.goto("/settings");
  const signin = await startEmail(page, email);
  await enterCode(page, signin.code);
  await expect(signin.sheet).not.toBeVisible();
  const handle = await page.locator("#account strong").textContent();
  if (withFactor) {
    await page.getByRole("button", { name: "Add authenticator", exact: true }).click();
    await verifyEmailChange(page, email);
    const setup = page.getByRole("dialog", { name: "Add authenticator", exact: true });
    const secret = (await setup.getByTestId("authenticator-secret").textContent())?.trim() ?? "";
    await setup.getByRole("textbox", { name: "Six-digit code" }).fill(totp(secret));
    await setup.getByRole("button", { name: "Confirm", exact: true }).click();
    const codes = page.getByRole("dialog", { name: "Save recovery codes" });
    await expect(codes.locator("li")).toHaveCount(10, { timeout: 20_000 });
    await codes.getByRole("button", { name: "Close", exact: true }).click();
    await expect(page.getByText("Authenticator codes are on.", { exact: true })).toBeVisible();
  }
  await page.locator("#account").getByRole("button", { name: "Sign out", exact: true }).click();
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  await page.getByRole("button", { name: "Use a passkey", exact: true }).click();
  await page.getByRole("link", { name: "Recover account", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Recover account", exact: true })).toBeVisible();
  // The email input is server-rendered. Wait for the challenge before typing into it.
  const send = page.getByRole("button", { name: "Send code", exact: true });
  await expect(send).toBeEnabled();
  await page.getByRole("textbox", { name: "Email", exact: true }).fill(email);
  const after = Date.now();
  await send.click();
  const code = page.getByRole("textbox", { name: "Six-digit code" });
  await expect(code).toBeVisible();
  await code.fill(await emailCode(email, after));
  const verified = page.waitForResponse((response) =>
    response.url().endsWith("/v1/auth/recovery/verify"),
  );
  await page.getByRole("button", { name: "Start recovery", exact: true }).click();
  const response = await verified;
  expect(response.status()).toBe(202);
  const wait = await response.json();
  expect(Date.parse(wait.eligibleAt) - Date.now()).toBeGreaterThan(71.9 * 3600_000);
  expect(Date.parse(wait.eligibleAt) - Date.now()).toBeLessThanOrEqual(72 * 3600_000);
  await expect(page.getByRole("status", { name: "Recovery state" })).toHaveText(
    "Recovery is waiting.",
  );
  await expect(page.getByRole("button", { name: "Send fresh code", exact: true })).toBeDisabled();
  const early = await page.evaluate(
    async (recoveryToken) =>
      (
        await fetch("http://localhost:8081/v1/auth/recovery/finish", {
          method: "POST",
          credentials: "include",
          headers: { "Content-Type": "application/json", "X-Cogore-CSRF": "1" },
          body: JSON.stringify({ recoveryToken }),
        })
      ).status,
    wait.recoveryToken as string,
  );
  expect(early).toBe(400);
  return { email, handle, after, wait };
}

test("recovery waits for 72 hours, survives reload, and the notice cancels it", async ({
  page,
}, testInfo) => {
  test.setTimeout(60_000);
  const { email, after } = await requestRecovery(page);
  const returnLink = page.url();
  expect(returnLink).toContain("#token=");
  await page.reload();
  await expect(page.getByRole("status", { name: "Recovery state" })).toHaveText(
    "Recovery is waiting.",
  );
  for (const theme of ["oxblood", "white-mask"]) {
    await page.emulateMedia({ colorScheme: theme === "oxblood" ? "dark" : "light" });
    await expect(page.locator("html")).toHaveAttribute("data-theme", theme);
    await expect
      .poll(() =>
        page.evaluate(() =>
          getComputedStyle(document.documentElement).getPropertyValue("--mask").trim(),
        ),
      )
      .toBe(theme === "oxblood" ? "#050505" : "#fafafa");
    // Text colors ease to the new theme. Check contrast on the final colors.
    await page.evaluate(() =>
      Promise.all(
        document
          .getAnimations()
          .filter((motion) => motion instanceof CSSTransition)
          .map((motion) => motion.finished),
      ).then(() => true),
    );
    const analysis = await new AxeBuilder({ page }).analyze();
    expect(
      analysis.violations.filter((issue) => ["serious", "critical"].includes(issue.impact ?? "")),
    ).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true,
    );
    await page.screenshot({ path: testInfo.outputPath(`recovery-${theme}.png`), fullPage: true });
  }
  await page.goto(await recoveryCancelLink(email, after));
  await expect(page.getByRole("button", { name: "Cancel recovery", exact: true })).toBeVisible();
  await expect(page).not.toHaveURL(/recoveryCancel/);
  await page.getByRole("button", { name: "Cancel recovery", exact: true }).click();
  await expect(page.getByRole("status").filter({ hasText: "Recovery cancelled." })).toBeVisible();
  await page.goto(returnLink);
  await expect(page.getByRole("status", { name: "Recovery state" })).toHaveText(
    "Recovery was cancelled.",
  );
  await expect(page.getByRole("button", { name: "Finish recovery", exact: true })).toHaveCount(0);
});

test("recovery completes after the stored wait and rotates the account session", async ({
  page,
}) => {
  test.setTimeout(60_000);
  // The real passkey and TOTP removal case is in b2-security.spec.ts.
  // This email-only case also keeps the normal three-send limit.
  const { email, handle, wait } = await requestRecovery(page);
  await makeRecoveryReady(email);
  await page.getByRole("button", { name: "Check status", exact: true }).click();
  await expect(page.getByRole("status", { name: "Recovery state" })).toHaveText(
    "Recovery is ready.",
  );
  const freshAfter = Date.now();
  await page.getByRole("button", { name: "Send fresh code", exact: true }).click();
  const finishCode = await emailCode(email, freshAfter);
  await page.getByRole("textbox", { name: "Six-digit code" }).fill(finishCode);
  await page.getByRole("button", { name: "Finish recovery", exact: true }).click();
  await expect(page.getByRole("status")).toHaveText(
    "Account recovered. Your old sign-in factors and sessions were removed.",
  );
  await expect(page).not.toHaveURL(/token=/);
  const replay = await page.evaluate(
    async ({ recoveryToken, code }) =>
      (
        await fetch("http://localhost:8081/v1/auth/recovery/finish", {
          method: "POST",
          credentials: "include",
          headers: { "Content-Type": "application/json", "X-Cogore-CSRF": "1" },
          body: JSON.stringify({ recoveryToken, code }),
        })
      ).status,
    { recoveryToken: wait.recoveryToken as string, code: finishCode },
  );
  expect(replay).toBe(400);
  await page.getByRole("link", { name: "Set up security", exact: true }).click();
  await expect(page.locator("#account strong")).toHaveText(handle ?? "");
  await expect(page.locator("#account")).toContainText(email);
  await expect(page.getByRole("button", { name: "Add authenticator", exact: true })).toBeVisible();
});
