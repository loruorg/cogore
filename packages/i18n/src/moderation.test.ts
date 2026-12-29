import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { locales } from "./index";

it("has all fixed private-report messages in every locale without placeholders", () => {
  const keys = [
    "profile",
    "room",
    "chat",
    "level",
    "title",
    "reason",
    "privacy",
    "send",
    "sending",
    "sent",
    "received",
    "close",
    "cancel",
    "signin",
    "signinHelp",
    "required",
    "offline",
    "failed",
    "limit",
    "unavailable",
    "accountChanged",
    "checking",
  ].map((suffix) => `moderation.report.${suffix}`);
  for (const locale of locales) {
    const messages = JSON.parse(
      readFileSync(new URL(`../messages/${locale}.json`, import.meta.url), "utf8"),
    ) as Record<string, string>;
    expect(
      Object.keys(messages)
        .filter((key) => key.startsWith("moderation.report."))
        .sort(),
      locale,
    ).toEqual([...keys].sort());
    for (const key of keys) {
      expect(typeof messages[key], `${locale}: ${key}`).toBe("string");
      expect(messages[key]?.trim(), `${locale}: ${key}`).toBeTruthy();
      expect(messages[key], `${locale}: ${key}`).not.toMatch(/[{}\r\n]/);
    }
  }
});
