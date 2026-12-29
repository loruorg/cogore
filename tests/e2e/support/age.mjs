import { expect } from "@playwright/test";

/**
 * After the six-digit code, a new account answers "I am 16 or older" once (the same step as
 * `enterCode` in support/auth.ts). An existing account goes on with no question.
 */
export async function answerAge(page) {
  const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
  const age = page.getByRole("dialog", { name: "One question first", exact: true });
  await expect.poll(async () => (await age.isVisible()) || !(await sheet.isVisible())).toBe(true);
  if (await age.isVisible()) {
    await age.getByRole("checkbox", { name: "I am 16 or older.", exact: true }).check();
    await age.getByRole("button", { name: "Create account", exact: true }).click();
    await expect(age).not.toBeVisible({ timeout: 15_000 });
  }
}
