import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { locales } from "./index";

const keys = [
  "title",
  "help",
  "incoming",
  "outgoing",
  "accepted",
  "empty",
  "noIncoming",
  "noOutgoing",
  "send",
  "signIn",
  "sent",
  "connected",
  "review",
  "accept",
  "decline",
  "cancel",
  "remove",
  "more",
  "loading",
  "retry",
  "loadError",
  "added",
  "cancelled",
  "removed",
]
  .map((key) => `friends.${key}`)
  .concat(["services.failed", "services.reload"]);
it("has all fixed friend and service recovery messages in all supported locales", () => {
  for (const locale of locales) {
    const messages = JSON.parse(
      readFileSync(new URL(`../messages/${locale}.json`, import.meta.url), "utf8"),
    ) as Record<string, string>;
    for (const key of keys) {
      const value = messages[key];
      expect(value, `${locale}:${key}`).toBeTypeOf("string");
      expect(value?.trim().length, `${locale}:${key}`).toBeGreaterThan(0);
      expect(value, `${locale}:${key}`).not.toMatch(/[{}<>]/);
    }
  }
});
