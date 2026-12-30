import { randomUUID } from "node:crypto";
import { expect, test } from "@playwright/test";
import { confirmLinkAge, providerProfile, startEmail } from "./support/auth";
import { accountProgress, expectSavedFirstLevelPass, winFirstLevel } from "./support/d-account";
import { emailLink } from "./support/email-link";
import { localAttempts } from "./support/progress";

for (const method of ["email link", "GitHub"] as const) {
  for (const keep of [true, false]) {
    test(`${method} return waits for the ${keep ? "account default" : "device-only choice"} after a guest win`, async ({
      page,
      context,
    }) => {
      test.setTimeout(60_000);
      const email = `return-${randomUUID()}@example.test`;
      await winFirstLevel(page);
      expect(await localAttempts(page)).toBe(1);
      await page.goto("/settings");
      let claims = 0;
      let uploads = 0;
      let uploaded = 0;
      page.on("request", (request) => {
        if (request.method() !== "POST") return;
        if (request.url().endsWith("/v1/me/progress/claim")) claims++;
        if (request.url().endsWith("/v1/runs")) uploads++;
      });
      page.on("requestfinished", (request) => {
        if (request.method() === "POST" && request.url().endsWith("/v1/runs")) uploaded++;
      });
      if (method === "email link") {
        const signin = await startEmail(page, email);
        await signin.sheet.getByRole("button", { name: "Close", exact: true }).click();
        await page.goto(await emailLink(email));
        expect(claims).toBe(0);
        await page.getByRole("button", { name: "Sign in", exact: true }).click();
      } else {
        const response = await context.request.put(providerProfile, {
          data: {
            id: Date.now() * 1000 + Math.floor(Math.random() * 1000),
            login: `return-${randomUUID()}`,
            email,
            verified: true,
          },
        });
        expect(response.ok()).toBe(true);
        await page.getByRole("button", { name: "Sign in", exact: true }).click();
        await page.getByRole("link", { name: "Continue with GitHub", exact: true }).click();
      }
      await confirmLinkAge(page);
      const choice = page.getByRole("dialog", { name: "Keep your progress", exact: true });
      await expect(choice).toBeVisible();
      await expect(page).toHaveURL(
        method === "GitHub" ? "/signin/link?from=%2Fsettings#complete" : "/signin/link#complete",
      );
      expect(claims).toBe(0);
      expect(uploads).toBe(0);
      // A completed return stays pending through reload. Background account reads must not claim it.
      await page.reload();
      await expect(choice).toBeVisible();
      expect(claims).toBe(0);
      expect(uploads).toBe(0);
      await choice
        .getByRole("button", {
          name: keep
            ? method === "GitHub"
              ? "Close"
              : "Keep progress in this account"
            : "Keep this device only",
          exact: true,
        })
        .click();
      await expect(page.locator("#account")).toContainText(email);
      if (keep) await expect.poll(() => claims).toBe(1);
      else expect(claims).toBe(0);
      expect(await localAttempts(page)).toBe(1);
      // Let the kept win finish its upload before the page changes. A browser can stop a
      // request in flight on navigation, and the outbox then sends it again.
      if (keep) await expect.poll(() => uploaded).toBe(1);
      await expectSavedFirstLevelPass(page);
      if (keep) {
        // The sync line shows only in a play report, so read the account instead.
        await expect.poll(() => uploads).toBe(1);
        expect((await accountProgress(page)).map((entry) => entry.levelRef)).toEqual(["signal-01"]);
      } else {
        const progress = await (
          await context.request.get("http://localhost:8081/v1/me/progress")
        ).json();
        expect(progress.entries).toEqual([]);
        expect(uploads).toBe(0);
      }
      expect(await localAttempts(page)).toBe(1);
    });
  }
}
