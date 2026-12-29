import { randomUUID } from "node:crypto";
import { expect, test } from "@playwright/test";
import { emailCode, startEmail, totp } from "./support/auth";

test("passkey controls use a resident authenticator and keep an email fallback", async ({
  page,
  context,
  browserName,
}) => {
  test.setTimeout(60_000);
  await page.goto("/settings");
  if (browserName !== "chromium") {
    // These engines have no CDP virtual authenticator. Check the explicit capability fallback.
    await page.evaluate(() =>
      Object.defineProperty(window, "PublicKeyCredential", {
        configurable: true,
        value: undefined,
      }),
    );
    await page.getByRole("button", { name: "Sign in", exact: true }).click();
    const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
    await page.getByRole("button", { name: "Use a passkey", exact: true }).click();
    const passkeys = page.getByRole("dialog", { name: "Sign in with a passkey", exact: true });
    await passkeys.getByRole("button", { name: "Use passkey", exact: true }).click();
    await expect(passkeys.getByRole("alert")).toHaveText(
      "This browser cannot use passkeys. Use an email code.",
    );
    await passkeys.getByRole("button", { name: "Use email", exact: true }).click();
    await expect(sheet.getByRole("textbox", { name: "Email", exact: true })).toBeEnabled();
    return;
  }
  const cdp = await context.newCDPSession(page);
  await cdp.send("WebAuthn.enable");
  const { authenticatorId } = await cdp.send("WebAuthn.addVirtualAuthenticator", {
    options: {
      protocol: "ctap2",
      ctap2Version: "ctap2_1",
      transport: "internal",
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  });
  try {
    await page.getByRole("button", { name: "Sign in", exact: true }).click();
    const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
    const signupReply = page.waitForResponse((response) =>
      response.url().endsWith("/v1/auth/passkey/register/finish"),
    );
    await sheet.getByRole("button", { name: "Use a passkey", exact: true }).click();
    await page
      .getByRole("dialog", { name: "Sign in with a passkey", exact: true })
      .getByRole("button", { name: "Create passkey", exact: true })
      .click();
    const create = page.getByRole("dialog", { name: "Create passkey", exact: true });
    // A new account answers the age question before the passkey is made.
    await create.getByRole("checkbox", { name: "I am 16 or older.", exact: true }).check();
    await create.getByRole("button", { name: "Create on this device", exact: true }).click();
    await expect(sheet).not.toBeVisible({ timeout: 15_000 });
    const signup = await signupReply;
    const signupBody = await signup.json();
    expect(signupBody.recoveryCodes).toHaveLength(10);
    const savedCodes = page.getByRole("dialog", { name: "Save recovery codes", exact: true });
    await expect(savedCodes.locator("li")).toHaveCount(10);
    await savedCodes.getByRole("button", { name: "I saved the codes", exact: true }).click();
    const replay = await page.evaluate(async (body) => {
      const response = await fetch("http://localhost:8081/v1/auth/passkey/register/finish", {
        method: "POST",
        credentials: "include",
        headers: { "Content-Type": "application/json", "X-Cogore-CSRF": "1" },
        body: JSON.stringify(body),
      });
      return { status: response.status, body: await response.json() };
    }, signup.request().postDataJSON());
    expect(replay.status).toBe(400);
    expect(replay.body.recoveryCodes).toBeUndefined();
    await expect(page.getByText("Passkey account", { exact: true })).toBeVisible();
    const account = await page.locator("#account strong").textContent();
    await page.locator("#account").getByRole("button", { name: "Sign out", exact: true }).click();
    await page.getByRole("button", { name: "Sign in", exact: true }).click();
    await sheet.getByRole("button", { name: "Use a passkey", exact: true }).click();
    await page
      .getByRole("dialog", { name: "Sign in with a passkey", exact: true })
      .getByRole("button", { name: "Use passkey", exact: true })
      .click();
    await expect(
      page.getByRole("dialog", { name: "Sign in with a passkey", exact: true }),
    ).not.toBeVisible({ timeout: 15_000 });
    await expect(page.locator("#account strong")).toHaveText(account ?? "");
    const cookie = (await context.cookies("http://localhost:8081")).find(
      (value) => value.name === "cg_session",
    );
    expect(cookie?.httpOnly).toBe(true);
    await expect(page.getByRole("button", { name: "Add passkey", exact: true })).toBeEnabled();
    const key = page
      .locator(".security-list")
      .getByRole("button", { name: /^Remove / })
      .first();
    await key.click();
    const proof = page.getByRole("dialog", { name: "Verify this change", exact: true });
    await expect(proof.getByRole("button", { name: "Send code", exact: true })).toHaveCount(0);
    const failedRemoval = page.waitForResponse(
      (response) =>
        response.request().method() === "DELETE" && response.url().includes("/v1/me/passkeys/"),
    );
    await proof.getByRole("button", { name: "Use passkey", exact: true }).click();
    expect((await failedRemoval).status()).toBe(400);
    await expect(proof.getByRole("alert")).toBeVisible();
    await proof.getByRole("button", { name: "Close", exact: true }).click();
    await expect(key).toBeVisible();
    const email = `passkey-${randomUUID()}@example.test`;
    await page.getByRole("button", { name: "Add email", exact: true }).click();
    await proof.getByRole("button", { name: "Use passkey", exact: true }).click();
    const emailSheet = page.getByRole("dialog", { name: "Add email", exact: true });
    await emailSheet.getByRole("textbox", { name: "New email", exact: true }).fill(email);
    const after = Date.now();
    await emailSheet.getByRole("button", { name: "Send code", exact: true }).click();
    await emailSheet
      .getByRole("textbox", { name: "Six-digit code" })
      .fill(await emailCode(email, after));
    await emailSheet.getByRole("button", { name: "Save email", exact: true }).click();
    await expect(emailSheet).not.toBeVisible();
    await expect(page.locator("#account")).toContainText(email);
    await page.getByRole("button", { name: "Add authenticator", exact: true }).click();
    await proof.getByRole("button", { name: "Use passkey", exact: true }).click();
    const setup = page.getByRole("dialog", { name: "Add authenticator", exact: true });
    const secret = (await setup.getByTestId("authenticator-secret").textContent())?.trim() ?? "";
    await setup.getByRole("textbox", { name: "Six-digit code" }).fill(totp(secret));
    const added = page.waitForResponse((response) =>
      response.url().endsWith("/v1/me/totp/confirm"),
    );
    await setup.getByRole("button", { name: "Confirm", exact: true }).click();
    expect((await (await added).json()).codes).toEqual([]);
    await expect(setup).not.toBeVisible();
    await expect(page.getByRole("dialog", { name: "Save recovery codes" })).toHaveCount(0);
    await page.locator("#account").getByRole("button", { name: "Sign out", exact: true }).click();
    const signin = await startEmail(page, email);
    await signin.sheet.getByRole("textbox", { name: "Six-digit code" }).fill(signin.code);
    const mfa = page.getByRole("dialog", { name: "Verify sign-in", exact: true });
    await mfa.getByRole("button", { name: "Use passkey", exact: true }).click();
    await expect(mfa).not.toBeVisible();
    await expect(page.locator("#account strong")).toHaveText(account ?? "");
  } finally {
    await cdp.send("WebAuthn.removeVirtualAuthenticator", { authenticatorId });
  }
});
