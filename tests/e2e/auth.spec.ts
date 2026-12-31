import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { enterCode, finishEmailSignIn, startEmail, totp, verifyEmailChange } from "./support/auth";
import { accountProgress, expectSavedFirstLevelPass, winFirstLevel } from "./support/d-account";
import { openFirstLevel, solveFirstLevel } from "./support/first-level";
import { waitForControl } from "./support/offline-origin";
import { localAttempts } from "./support/progress";

test("the sign-in sheet has three actions, uses theme tokens, and defers the bot check", async ({
  page,
  isMobile,
}, testInfo) => {
  await page.setViewportSize(isMobile ? { width: 390, height: 844 } : { width: 1440, height: 900 });
  const thirdParty: string[] = [];
  page.on("request", (request) => {
    if (!["localhost", "127.0.0.1"].includes(new URL(request.url()).hostname))
      thirdParty.push(request.url());
  });
  await page.goto("/settings");
  for (const theme of ["Night", "Day"]) {
    await page.getByRole("button", { name: theme, exact: true }).click();
    await page.getByRole("button", { name: "Sign in", exact: true }).click();
    const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
    await expect(sheet).toBeVisible();
    await expect(sheet.getByRole("checkbox")).toHaveCount(0);
    await expect(
      sheet.locator("form button, .auth-signin-options button, .auth-signin-options a"),
    ).toHaveCount(3);
    await expect(sheet.getByRole("button", { name: "Create passkey", exact: true })).toHaveCount(0);
    await expect(
      sheet.getByRole("link", { name: "Continue with GitHub", exact: true }).locator("svg"),
    ).toHaveCount(1);
    await expect(sheet.getByTestId("bot-check")).toHaveCount(0);
    expect(thirdParty).toEqual([]);
    // The sheet rises into place. Measure its resting box.
    await sheet.evaluate((node) =>
      Promise.all(node.getAnimations().map((motion) => motion.finished)).then(() => true),
    );
    const bounds = await sheet.boundingBox();
    expect(bounds).not.toBeNull();
    if (!bounds) throw new Error("The open sheet has no layout box.");
    if (isMobile) expect(Math.abs(bounds.y + bounds.height - 844)).toBeLessThanOrEqual(1);
    else {
      // Centered in the page width: a classic scrollbar gutter (Linux) is not page space.
      const width = await page.evaluate(() => document.body.getBoundingClientRect().width);
      expect(Math.abs(bounds.x + bounds.width / 2 - width / 2)).toBeLessThanOrEqual(4);
      expect(Math.abs(bounds.y + bounds.height / 2 - 450)).toBeLessThanOrEqual(4);
    }
    const colors = await sheet.evaluate((element, phone) => {
      const probe = document.createElement("div");
      // Phones add a strip of the sheet color under the bottom edge for the spring rise.
      probe.style.boxShadow = phone
        ? "var(--shadow-sheet), 0 48px 0 0 var(--glass-strong)"
        : "var(--shadow-sheet)";
      probe.style.backgroundColor = "var(--scrim)";
      document.body.append(probe);
      const actual = getComputedStyle(element);
      const result = {
        shadow: actual.boxShadow,
        expectedShadow: getComputedStyle(probe).boxShadow,
        backdrop: getComputedStyle(element, "::backdrop").backgroundColor,
        expectedBackdrop: getComputedStyle(probe).backgroundColor,
      };
      probe.remove();
      return result;
    }, isMobile);
    expect(colors.shadow).toBe(colors.expectedShadow);
    expect(colors.shadow).not.toBe("none");
    expect(colors.backdrop).toBe(colors.expectedBackdrop);
    const analysis = await new AxeBuilder({ page }).analyze();
    expect(
      analysis.violations.filter((issue) => ["serious", "critical"].includes(issue.impact ?? "")),
    ).toEqual([]);
    await page.screenshot({
      path: testInfo.outputPath(`signin-${theme.toLowerCase().replaceAll(" ", "-")}.png`),
    });
    await sheet
      .getByRole("textbox", { name: "Email", exact: true })
      .fill("local-layout@example.test");
    await expect(sheet.getByTestId("bot-check")).toHaveCount(1);
    await sheet.getByRole("button", { name: "Close", exact: true }).click();
  }
});

test("a guest can sign in without copying saved progress or uploading the prior win", async ({
  page,
}) => {
  test.setTimeout(45_000);
  const email = `no-claim-${randomUUID()}@example.test`;
  await winFirstLevel(page);
  // Sign-in lives in Settings. The win stays saved on this device.
  await page.goto("/settings");
  const signin = await startEmail(page, email);
  let copied = 0;
  page.on("request", (request) => {
    if (
      request.method() === "POST" &&
      ["/v1/runs", "/v1/me/progress/claim"].some((path) => request.url().endsWith(path))
    )
      copied++;
  });
  await enterCode(page, signin.code);
  const choice = page.getByRole("dialog", { name: "Keep your progress", exact: true });
  await expect(choice).toBeVisible();
  expect(copied).toBe(0);
  await choice.getByRole("button", { name: "Keep this device only", exact: true }).click();
  await expect(choice).not.toBeVisible();
  await expect(signin.sheet).not.toBeVisible();
  await expect(page.locator("#account")).toContainText(email);
  await expectSavedFirstLevelPass(page);
  expect(await localAttempts(page)).toBe(1);
  const progress = await page.evaluate(async () =>
    (await fetch("http://localhost:8081/v1/me/progress", { credentials: "include" })).json(),
  );
  expect(progress.entries).toEqual([]);
  expect(copied).toBe(0);
});

test("sign-in after a guest win verifies the saved run without adding another local attempt", async ({
  page,
}) => {
  test.setTimeout(45_000);
  await winFirstLevel(page);
  expect(await localAttempts(page)).toBe(1);
  await page.goto("/settings");
  const signin = await startEmail(page, `claim-${randomUUID()}@example.test`);
  const uploaded = page.waitForResponse(
    (response) => response.url().endsWith("/v1/runs") && response.request().method() === "POST",
  );
  await finishEmailSignIn(page, signin.code);
  await expect(signin.sheet).not.toBeVisible();
  const run = await uploaded;
  expect(run.status()).toBe(201);
  expect((await run.json()).verified).toBe(true);
  // The sync line shows only in a play report. Settings has none, so read the account.
  expect((await accountProgress(page)).map((entry) => entry.levelRef)).toEqual(["signal-01"]);
  expect(await localAttempts(page)).toBe(1);
  await expectSavedFirstLevelPass(page);
  expect(await localAttempts(page)).toBe(1);
});

test("closing the post-auth progress step uses the account default", async ({ page }) => {
  test.setTimeout(45_000);
  await winFirstLevel(page);
  await page.goto("/settings");
  const signin = await startEmail(page, `claim-close-${randomUUID()}@example.test`);
  let claims = 0;
  page.on("request", (request) => {
    if (request.method() === "POST" && request.url().endsWith("/v1/me/progress/claim")) claims++;
  });
  await enterCode(page, signin.code);
  const choice = page.getByRole("dialog", { name: "Keep your progress", exact: true });
  await expect(choice).toBeVisible();
  expect(claims).toBe(0);
  const upload = page.waitForResponse(
    (response) => response.url().endsWith("/v1/runs") && response.request().method() === "POST",
  );
  await page.keyboard.press("Escape");
  await expect(choice).not.toBeVisible();
  expect((await upload).status()).toBe(201);
  expect(claims).toBe(1);
  expect(await localAttempts(page)).toBe(1);
});

test("email sign-in, account settings, TOTP, recovery, export, and session revocation use the real API", async ({
  page,
  context,
}) => {
  // The export step-up waits for a new authenticator window (up to 30 s).
  test.setTimeout(100_000);
  const email = `browser-${randomUUID()}@example.test`;
  await page.goto("/settings");
  const first = await startEmail(page, email);
  const input = first.sheet.getByRole("textbox", { name: "Six-digit code" });
  await input.fill(first.code === "000000" ? "000001" : "000000");
  await expect(first.sheet.getByRole("alert")).toBeVisible();
  await expect(input).toBeEnabled();
  await enterCode(page, first.code);
  await expect(first.sheet).not.toBeVisible();
  await expect(page.locator("#account")).toContainText(email);
  const cookie = (await context.cookies("http://localhost:8081")).find(
    (cookie) => cookie.name === "cg_session",
  );
  expect(cookie?.httpOnly).toBe(true);
  expect(cookie?.sameSite).toBe("Lax");
  await page.getByRole("button", { name: "Night", exact: true }).click();
  await expect(page.getByRole("status", { name: "Settings status" })).toHaveText(
    "Settings saved and synced.",
  );
  const privacy = page.getByRole("checkbox", { name: "Public profile", exact: true });
  await privacy.setChecked(true);
  await expect(page.getByRole("status", { name: "Settings status" })).toHaveText("Privacy saved.");
  await waitForControl(page);
  await page.reload();
  await expect(page.locator("#account")).toContainText(email);
  await expect(privacy).toBeChecked();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "oxblood");

  // This case tests a completed live startup followed by offline play and queued upload.
  await openFirstLevel(page);
  await context.setOffline(true);
  await solveFirstLevel(page);
  await expect(page.getByRole("status", { name: "Progress sync" })).toContainText(
    "1 run waiting to sync.",
  );
  const uploaded = page.waitForResponse(
    (response) => response.url().endsWith("/v1/runs") && response.request().method() === "POST",
  );
  await context.setOffline(false);
  const upload = await uploaded;
  expect(upload.status()).toBe(201);
  expect((await upload.json()).verified).toBe(true);
  expect(upload.request().headers()["idempotency-key"]).toMatch(/^[\da-f-]{36}$/);
  await expect(page.getByRole("status", { name: "Progress sync" })).toHaveText("Progress synced.", {
    useInnerText: true,
  });
  let extraUploads = 0;
  page.on("request", (request) => {
    if (request.method() === "POST" && request.url().endsWith("/v1/runs")) extraUploads++;
  });
  await page.reload();
  await expect(page.locator('.goals li[data-state="pass"]')).toHaveCount(3, { timeout: 30_000 });
  expect(await localAttempts(page)).toBe(1);
  expect(extraUploads).toBe(0);
  await page.goto("/settings");
  await expect(page.locator("#account")).toContainText(email);

  await page.getByRole("button", { name: "Add authenticator", exact: true }).click();
  await verifyEmailChange(page, email);
  const setup = page.getByRole("dialog", { name: "Add authenticator", exact: true });
  const secret = (await setup.getByTestId("authenticator-secret").textContent())?.trim() ?? "";
  expect(secret.length).toBeGreaterThan(10);
  const setupCode = totp(secret);
  await setup.getByRole("textbox", { name: "Six-digit code" }).fill(setupCode);
  await setup.getByRole("button", { name: "Confirm", exact: true }).click();
  const recovery = page.getByRole("dialog", { name: "Save recovery codes" });
  await expect(recovery.locator("li")).toHaveCount(10, { timeout: 20_000 });
  const recoveryCode = (await recovery.locator("li").first().textContent()) ?? "";
  await recovery.getByRole("button", { name: "Close", exact: true }).click();
  await expect(page.getByText("Authenticator codes are on.", { exact: true })).toBeVisible();

  await page.getByRole("button", { name: "Export data", exact: true }).click();
  // Export needs a fresh proof (step-up). With an authenticator on it asks for a new code
  // (a code is used once, so wait for the next 30-second window), then shows the link.
  await expect.poll(() => totp(secret), { timeout: 40_000 }).not.toBe(setupCode);
  const proof = page.getByRole("dialog", { name: "Verify this change", exact: true });
  await proof.getByRole("textbox", { name: "Six-digit code" }).fill(totp(secret));
  await proof.getByRole("button", { name: "Verify", exact: true }).click();
  await expect(proof).not.toBeVisible();
  const download = page.getByRole("link", { name: "Download file" });
  await expect(download).toBeVisible();
  const signedUrl = await download.getAttribute("href");
  expect(new URL(signedUrl ?? "").hostname).toMatch(/^(localhost|127\.0\.0\.1)$/);
  const exported = await context.request.get(signedUrl ?? "");
  expect(exported.ok()).toBe(true);
  const exportedText = await exported.text();
  expect(exportedText).toContain(email);
  expect(exportedText).not.toContain(secret);
  expect(exportedText).not.toContain(recoveryCode);

  await page.locator("#account").getByRole("button", { name: "Sign out", exact: true }).click();
  await expect(page.getByRole("button", { name: "Sign in", exact: true })).toBeVisible();
  const second = await startEmail(page, email);
  await second.sheet.getByRole("textbox", { name: "Six-digit code" }).fill(second.code);
  const mfa = page.getByRole("dialog", { name: "Verify sign-in" });
  await expect(mfa).toBeVisible();
  await mfa.getByRole("button", { name: "Use recovery code", exact: true }).click();
  await mfa.getByRole("textbox", { name: "Recovery code", exact: true }).fill(recoveryCode);
  await mfa.getByRole("button", { name: "Verify", exact: true }).click();
  await expect(mfa).not.toBeVisible();
  const progressChoice = page.getByRole("dialog", { name: "Keep your progress", exact: true });
  await expect(progressChoice).toBeVisible();
  await progressChoice
    .getByRole("button", { name: "Keep progress in this account", exact: true })
    .click();
  await expect(progressChoice).not.toBeVisible();
  await expect(page.locator("#account")).toContainText(email);
  await expect(page.getByText(/This session/)).toBeVisible();
  await page.getByRole("button", { name: "Sign out everywhere", exact: true }).click();
  await expect(page.getByRole("button", { name: "Sign in", exact: true })).toBeVisible();
  expect(
    await page.evaluate(
      async () => (await fetch("http://localhost:8081/v1/me", { credentials: "include" })).status,
    ),
  ).toBe(401);
});

test("guest appearance settings persist and the sign-in sheet restores keyboard focus", async ({
  page,
}, testInfo) => {
  await page.goto("/settings");
  await expect(page.getByRole("button", { name: "Day", exact: true })).toBeEnabled();
  for (const theme of ["Night", "Day"]) {
    await page.getByRole("button", { name: theme, exact: true }).click();
    await expect(page.getByRole("status", { name: "Settings status" })).toHaveText(
      "Settings saved on this device.",
    );
    const themeId = theme === "Night" ? "oxblood" : "white-mask";
    await expect(page.locator("html")).toHaveAttribute("data-theme", themeId);
    // Verify the theme on the next page before measuring all sections, including those off screen.
    await waitForControl(page);
    await page.reload();
    await expect(page.locator("html")).toHaveAttribute("data-theme", themeId);
    await expect(page.getByRole("button", { name: theme, exact: true })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    const analysis = await new AxeBuilder({ page }).analyze();
    expect(
      analysis.violations.filter((issue) => ["serious", "critical"].includes(issue.impact ?? "")),
    ).toEqual([]);
    await page.screenshot({
      path: testInfo.outputPath(`settings-${theme.toLowerCase().replaceAll(" ", "-")}.png`),
      fullPage: true,
    });
  }
  await page.getByRole("checkbox", { name: "Reduce motion", exact: true }).check();
  await expect(page.getByRole("status", { name: "Settings status" })).toHaveText(
    "Settings saved on this device.",
  );
  await page.getByRole("combobox", { name: "Board label size", exact: true }).selectOption("18");
  await expect(page.getByRole("status", { name: "Settings status" })).toHaveText(
    "Settings saved on this device.",
  );
  await page.getByRole("combobox", { name: "Routing style", exact: true }).selectOption("direct");
  await expect(page.getByRole("status", { name: "Settings status" })).toHaveText(
    "Settings saved on this device.",
  );
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "white-mask");
  await expect(page.getByRole("checkbox", { name: "Reduce motion", exact: true })).toBeChecked();
  await expect(page.getByRole("combobox", { name: "Board label size", exact: true })).toHaveValue(
    "18",
  );
  await expect(page.getByRole("combobox", { name: "Routing style", exact: true })).toHaveValue(
    "direct",
  );
  const open = page.getByRole("button", { name: "Sign in", exact: true });
  const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
  for (const method of ["pointer", "keyboard"]) {
    if (method === "pointer") await open.click();
    else await open.press("Enter");
    await expect(sheet).toBeVisible();
    await expect(sheet.locator(".auth-signin-options")).toHaveAttribute("aria-busy", "false");
    await page.keyboard.press("Escape");
    await expect(sheet).toBeHidden();
    await expect(open).toBeFocused();
  }
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});
