import { createHmac } from "node:crypto";
import { expect, type Page } from "@playwright/test";

const mail = process.env.TEST_MAILPIT_URL ?? "http://127.0.0.1:8025";
/** Profile fixture of the local GitHub stand-in, on the port that start-backend.mjs uses. */
export const providerProfile = `http://localhost:${process.env.TEST_PROVIDER_PORT ?? "8099"}/fixture/profile`;
const usedMessages = new Set<string>();
export async function emailCode(email: string, after: number) {
  let code = "";
  let messageId = "";
  await expect
    .poll(
      async () => {
        const response = await fetch(`${mail}/api/v1/messages?limit=100`);
        if (!response.ok) throw new Error(`Mailpit returned ${response.status}`);
        const data = (await response.json()) as {
          messages: Array<{
            ID: string;
            Subject: string;
            Created: string;
            To: Array<{ Address: string }>;
          }>;
        };
        const message = data.messages.find(
          (message) =>
            message.To.some((to) => to.Address === email) &&
            !usedMessages.has(message.ID) &&
            /\b\d{6}\b/.test(message.Subject) &&
            Date.parse(message.Created) >= after - 1000,
        );
        code = message?.Subject.match(/\b\d{6}\b/)?.[0] ?? "";
        messageId = message?.ID ?? "";
        return code.length;
      },
      { timeout: 15_000, message: "A real email with a new code must arrive in Mailpit" },
    )
    .toBe(6);
  usedMessages.add(messageId);
  return code;
}
export async function startEmail(page: Page, email: string) {
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
  await sheet.getByRole("textbox", { name: "Email", exact: true }).fill(email);
  const after = Date.now();
  await sheet.getByRole("button", { name: "Send code", exact: true }).click();
  // The code request sends real mail through the local mail service; allow for a slow send.
  await expect(sheet.getByRole("textbox", { name: "Six-digit code" })).toBeVisible({
    timeout: 15_000,
  });
  return { sheet, code: await emailCode(email, after) };
}
/** Enter the code. A new account then asks "I am 16 or older" once; answer it. */
export async function enterCode(page: Page, code: string) {
  const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
  await sheet.getByRole("textbox", { name: "Six-digit code" }).fill(code);
  const age = page.getByRole("dialog", { name: "One question first", exact: true });
  await expect.poll(async () => (await age.isVisible()) || !(await sheet.isVisible())).toBe(true);
  if (await age.isVisible()) {
    await age.getByRole("checkbox", { name: "I am 16 or older.", exact: true }).check();
    await age.getByRole("button", { name: "Create account", exact: true }).click();
    await expect(age).not.toBeVisible({ timeout: 15_000 });
  }
}
/**
 * On /signin/link a new account answers "I am 16 or older" once, after an email link
 * ("Create account") or a GitHub return ("Continue with GitHub"). Use it before the
 * "Keep your progress" step that follows a guest win.
 */
export async function confirmLinkAge(page: Page) {
  const age = page.getByRole("checkbox", { name: "I am 16 or older.", exact: true });
  const choice = page.getByRole("dialog", { name: "Keep your progress", exact: true });
  await expect
    .poll(async () => (await age.isVisible()) || (await choice.isVisible()), { timeout: 20_000 })
    .toBe(true);
  if (!(await age.isVisible())) return;
  await age.check();
  const create = page.getByRole("button", { name: "Create account", exact: true });
  if (await create.isVisible()) await create.click();
  else await page.getByRole("link", { name: "Continue with GitHub", exact: true }).click();
}
/** Finish an email sign-in. Keep saved progress only after the post-auth step is shown. */
export async function finishEmailSignIn(page: Page, code: string) {
  await enterCode(page, code);
  await expect(page.getByRole("dialog", { name: "Sign in", exact: true })).not.toBeVisible();
  const choice = page.getByRole("dialog", { name: "Keep your progress", exact: true });
  if (await choice.isVisible())
    await choice
      .getByRole("button", { name: "Keep progress in this account", exact: true })
      .click();
  await expect(choice).not.toBeVisible();
}
export async function verifyEmailChange(page: Page, email: string) {
  const proof = page.getByRole("dialog", { name: "Verify this change", exact: true });
  const after = Date.now();
  await proof.getByRole("button", { name: "Send code", exact: true }).click();
  await proof.getByRole("textbox", { name: "Six-digit code" }).fill(await emailCode(email, after));
  await proof.getByRole("button", { name: "Verify", exact: true }).click();
  await expect(proof).not.toBeVisible();
}
export function totp(secret: string) {
  const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  let bits = 0,
    value = 0;
  const bytes: number[] = [];
  for (const char of secret.toUpperCase().replace(/=+$/, "")) {
    const digit = alphabet.indexOf(char);
    if (digit < 0) throw new Error("Invalid TOTP setup secret");
    value = (value << 5) | digit;
    bits += 5;
    if (bits >= 8) {
      bits -= 8;
      bytes.push((value >>> bits) & 255);
    }
  }
  const count = Buffer.alloc(8);
  count.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30000)));
  const digest = createHmac("sha1", Buffer.from(bytes)).update(count).digest();
  const offset = (digest.at(-1) ?? 0) & 15;
  return ((digest.readUInt32BE(offset) & 0x7fffffff) % 1000000).toString().padStart(6, "0");
}
