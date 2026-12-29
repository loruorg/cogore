import { randomUUID } from "node:crypto";
import { expect, test } from "@playwright/test";
import { emailCode, enterCode, startEmail, totp } from "./support/auth";
import { emailLink } from "./support/email-link";
import { makeRecoveryReady } from "./support/recovery";

test("a mail scanner and link preview cannot sign in before the player confirms", async ({
  page,
  context,
}) => {
  test.setTimeout(60_000);
  const email = `link-${randomUUID()}@example.test`;
  await page.goto("/settings");
  const signin = await startEmail(page, email);
  await signin.sheet.getByRole("button", { name: "Close", exact: true }).click();
  const link = await emailLink(email);
  const token = new URLSearchParams(new URL(link).hash.slice(1)).get("t");
  const scanner = await context.request.get(`http://localhost:8081/v1/auth/email/link?t=${token}`, {
    maxRedirects: 0,
  });
  expect(scanner.status()).toBe(303);
  expect(scanner.headers()["set-cookie"]).toBeUndefined();
  let confirmations = 0;
  page.on("request", (request) => {
    if (request.method() === "POST" && request.url().endsWith("/v1/auth/email/link"))
      confirmations++;
  });
  await page.goto(link);
  await expect(page.getByText("l***@example.test", { exact: true })).toBeVisible();
  expect(confirmations).toBe(0);
  expect((await context.request.get("http://localhost:8081/v1/me")).status()).toBe(401);
  await page.reload();
  await expect(page.getByRole("button", { name: "Sign in", exact: true })).toBeEnabled();
  expect(confirmations).toBe(0);
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  // A new account answers the age question; the same link then signs in.
  await page.getByRole("checkbox", { name: "I am 16 or older.", exact: true }).check();
  await page.getByRole("button", { name: "Create account", exact: true }).click();
  await expect(page.locator("#account")).toContainText(email);
  // The first confirmation asked for the age answer; the second signed in.
  expect(confirmations).toBe(2);
  await page.goto(link);
  await expect(page.getByRole("alert")).toBeVisible();
  await expect(page.getByRole("button", { name: "Sign in", exact: true })).toHaveCount(0);
});

test("an existing session can cancel recovery and cannot add a factor without step-up", async ({
  page,
  browser,
}) => {
  test.setTimeout(60_000);
  const email = `cancel-${randomUUID()}@example.test`;
  await page.goto("/settings");
  const signin = await startEmail(page, email);
  await enterCode(page, signin.code);
  await expect(signin.sheet).not.toBeVisible();
  const guards = await page.evaluate(async () => {
    const requests = [
      ["/v1/me/totp/setup", {}],
      ["/v1/me/totp/confirm", { code: "000000" }],
      ["/v1/me/passkeys/register/start", { name: "Test" }],
      ["/v1/me/passkeys/register/finish", { challengeId: "unused", credential: {} }],
    ] as const;
    const values = [];
    for (const [path, body] of requests) {
      const response = await fetch(`http://localhost:8081${path}`, {
        method: "POST",
        credentials: "include",
        headers: { "Content-Type": "application/json", "X-Cogore-CSRF": "1" },
        body: JSON.stringify(body),
      });
      values.push({ status: response.status, code: (await response.json()).code });
    }
    return values;
  });
  expect(guards).toEqual(Array.from({ length: 4 }, () => ({ status: 403, code: "auth.step_up" })));
  for (const returnTo of ["/\u0001", "/\t", `/${"x".repeat(600)}`, "//other.test", "/\\x"]) {
    const response = await page.request.get("http://localhost:8081/v1/auth/github/start", {
      params: { return_to: returnTo },
      maxRedirects: 0,
    });
    expect(response.status()).toBe(400);
  }
  const other = await browser.newContext();
  try {
    const recovery = await other.newPage();
    await recovery.goto(new URL("/recover", page.url()).href);
    await recovery.getByRole("textbox", { name: "Email", exact: true }).fill(email);
    const after = Date.now();
    await recovery.getByRole("button", { name: "Send code", exact: true }).click();
    await recovery
      .getByRole("textbox", { name: "Six-digit code" })
      .fill(await emailCode(email, after));
    await recovery.getByRole("button", { name: "Start recovery", exact: true }).click();
    await expect(recovery.getByRole("status", { name: "Recovery state" })).toHaveText(
      "Recovery is waiting.",
    );
    await page.reload();
    const notice = page.getByRole("complementary", { name: "Account recovery notice" });
    await expect(notice).toBeVisible();
    await notice.getByRole("button", { name: "Cancel recovery", exact: true }).click();
    await expect(notice).toHaveCount(0);
    await recovery.getByRole("button", { name: "Check status", exact: true }).click();
    await expect(recovery.getByRole("status", { name: "Recovery state" })).toHaveText(
      "Recovery was cancelled.",
    );
  } finally {
    await other.close();
  }
});

test("recovery removes a real passkey, TOTP factor, and old session after fresh email proof", async ({
  page,
  context,
  browser,
  browserName,
}, testInfo) => {
  test.skip(
    browserName !== "chromium",
    "A local CDP authenticator is required for this full factor-removal case.",
  );
  test.setTimeout(90_000);
  const email = `recover-${randomUUID()}@example.test`;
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
  const other = await browser.newContext({
    viewport: page.viewportSize(),
    isMobile: testInfo.project.use.isMobile ?? false,
    hasTouch: testInfo.project.use.hasTouch ?? false,
    ...(testInfo.project.use.userAgent ? { userAgent: testInfo.project.use.userAgent } : {}),
    deviceScaleFactor: testInfo.project.use.deviceScaleFactor ?? 1,
  });
  try {
    await page.goto("/settings");
    await page.getByRole("button", { name: "Sign in", exact: true }).click();
    await page.getByRole("button", { name: "Use a passkey", exact: true }).click();
    await page.getByRole("button", { name: "Create passkey", exact: true }).click();
    const registered = page.waitForResponse(
      (response) =>
        response.request().method() === "POST" &&
        response.url().endsWith("/v1/auth/passkey/register/finish"),
    );
    // A new account answers the age question before the passkey is made.
    await page.getByRole("checkbox", { name: "I am 16 or older.", exact: true }).check();
    await page.getByRole("button", { name: "Create on this device", exact: true }).click();
    const registeredResponse = await registered;
    expect(registeredResponse.status()).toBe(200);
    expect((await registeredResponse.json()).recoveryCodes).toHaveLength(10);
    const codes = page.getByRole("dialog", { name: "Save recovery codes", exact: true });
    await expect(codes.locator("li")).toHaveCount(10);
    await codes.getByRole("button", { name: "I saved the codes", exact: true }).click();
    await page.getByRole("button", { name: "Add email", exact: true }).click();
    const proof = page.getByRole("dialog", { name: "Verify this change", exact: true });
    await proof.getByRole("button", { name: "Use passkey", exact: true }).click();
    const addEmail = page.getByRole("dialog", { name: "Add email", exact: true });
    await addEmail.getByRole("textbox", { name: "New email", exact: true }).fill(email);
    const sent = Date.now();
    await addEmail.getByRole("button", { name: "Send code", exact: true }).click();
    await addEmail
      .getByRole("textbox", { name: "Six-digit code" })
      .fill(await emailCode(email, sent));
    await addEmail.getByRole("button", { name: "Save email", exact: true }).click();
    await expect(addEmail).not.toBeVisible();
    await page.getByRole("button", { name: "Add authenticator", exact: true }).click();
    await proof.getByRole("button", { name: "Use passkey", exact: true }).click();
    const setup = page.getByRole("dialog", { name: "Add authenticator", exact: true });
    const secret = (await setup.getByTestId("authenticator-secret").textContent())?.trim() ?? "";
    await setup.getByRole("textbox", { name: "Six-digit code" }).fill(totp(secret));
    await setup.getByRole("button", { name: "Confirm", exact: true }).click();
    await expect(setup).not.toBeVisible();
    await expect(page.getByText("Authenticator codes are on.", { exact: true })).toBeVisible();
    expect((await context.request.get("http://localhost:8081/v1/me")).status()).toBe(200);

    // The original session stays open. Recovery uses an anonymous context.
    const recovery = await other.newPage();
    await recovery.goto(new URL("/recover", page.url()).href);
    await recovery.getByRole("textbox", { name: "Email", exact: true }).fill(email);
    const recoverySent = Date.now();
    await recovery.getByRole("button", { name: "Send code", exact: true }).click();
    await recovery
      .getByRole("textbox", { name: "Six-digit code" })
      .fill(await emailCode(email, recoverySent));
    const started = recovery.waitForResponse((response) =>
      response.url().endsWith("/v1/auth/recovery/verify"),
    );
    await recovery.getByRole("button", { name: "Start recovery", exact: true }).click();
    const wait = await (await started).json();
    expect(Date.parse(wait.eligibleAt) - Date.now()).toBeGreaterThan(71.9 * 3600_000);
    await expect(
      recovery.getByRole("button", { name: "Send fresh code", exact: true }),
    ).toBeDisabled();
    await makeRecoveryReady(email);
    await recovery.getByRole("button", { name: "Check status", exact: true }).click();
    await expect(recovery.getByRole("status", { name: "Recovery state" })).toHaveText(
      "Recovery is ready.",
    );
    const finishSent = Date.now();
    await recovery.getByRole("button", { name: "Send fresh code", exact: true }).click();
    await recovery
      .getByRole("textbox", { name: "Six-digit code" })
      .fill(await emailCode(email, finishSent));
    await recovery.getByRole("button", { name: "Finish recovery", exact: true }).click();
    await expect(recovery.getByRole("status")).toHaveText(
      "Account recovered. Your old sign-in factors and sessions were removed.",
    );
    expect((await context.request.get("http://localhost:8081/v1/me")).status()).toBe(401);
    const current = await (await other.request.get("http://localhost:8081/v1/me")).json();
    expect(current.email).toBe(email);
    expect(current.mfaEnabled).toBe(false);
    expect(current.hasPasskeys).toBe(false);
    const keys = await (await other.request.get("http://localhost:8081/v1/me/passkeys")).json();
    expect(keys).toEqual({ items: [] });
    await recovery.getByRole("link", { name: "Set up security", exact: true }).click();
    await expect(
      recovery.getByRole("button", { name: "Add authenticator", exact: true }),
    ).toBeVisible();

    // The virtual device still holds its old credential, but the server must reject it.
    await page.reload();
    await page.getByRole("button", { name: "Sign in", exact: true }).click();
    await page.getByRole("button", { name: "Use a passkey", exact: true }).click();
    await page.getByRole("button", { name: "Use passkey", exact: true }).click();
    await expect(
      page.getByRole("dialog", { name: "Sign in with a passkey", exact: true }).getByRole("alert"),
    ).toBeVisible();
  } finally {
    await other.close();
    await cdp.send("WebAuthn.removeVirtualAuthenticator", { authenticatorId });
  }
});
