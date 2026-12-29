import { expect, type Locator } from "@playwright/test";

/**
 * Fill a number field and check that it holds the value. Closing a report moves the focus
 * one frame later (closeReport in features/play/Play.tsx). On WebKit a fill in that frame
 * can lose its text, so the fill runs again until the field holds the value.
 */
export async function fillNumber(input: Locator, value: string, commit = false) {
  await expect(async () => {
    await input.fill(value);
    if (commit) await input.press("Tab");
    await expect(input).toHaveValue(value, { timeout: 1_000 });
  }).toPass({ timeout: 10_000 });
}
