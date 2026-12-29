import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { locales } from "./index";

describe("daily reminder messages", () => {
  it("has the same fixed keys and no placeholders in every locale", () => {
    for (const locale of locales) {
      const messages = JSON.parse(
        readFileSync(new URL(`../messages/${locale}.json`, import.meta.url), "utf8"),
      ) as Record<string, string>;
      for (const key of [
        "email.daily.subject",
        "email.daily.play",
        "email.daily.settings",
        "email.dailyReminder.unsubscribe",
        "email.unsubscribe.confirm",
      ]) {
        expect(messages[key], `${locale}: ${key}`).toBeTruthy();
        expect(messages[key]).not.toMatch(/[{}\r\n]/);
      }
    }
  });
  it("has the notification control labels without placeholders in every locale", () => {
    for (const locale of locales) {
      const messages = JSON.parse(
        readFileSync(new URL(`../messages/${locale}.json`, import.meta.url), "utf8"),
      ) as Record<string, string>;
      for (const suffix of [
        "title",
        "daily",
        "help",
        "address",
        "unverified",
        "timezone",
        "utc",
        "language",
        "saved",
        "saving",
      ]) {
        const text = messages[`settings.notifications.${suffix}`];
        expect(text, `${locale}: ${suffix}`).toBeTruthy();
        expect(text).not.toMatch(/[{}\r\n]/);
      }
    }
  });
});
