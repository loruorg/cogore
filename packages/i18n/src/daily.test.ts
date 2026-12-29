import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import en from "../messages/en.json";
import { locales } from "./index";

const keys = [
  "title",
  "next",
  "play",
  "return",
  "archive",
  "more",
  "ranks",
  "global",
  "country",
  "friends",
  "rank",
  "player",
  "score",
  "you",
  "emptyRanks",
  "signin",
  "rules",
  "closed",
  "local",
  "ranked",
  "practice",
  "offline",
  "loading",
  "unavailable",
  "assets",
  "retry",
  "noCountry",
  "guestFriends",
  "preview",
  "stars",
  "syncing",
  "refresh",
].map((key) => `daily.${key}`);

describe("Daily page messages", () => {
  it("supplies all 32 fixed messages in every launch locale", () => {
    for (const locale of locales) {
      const messages = JSON.parse(
        readFileSync(new URL(`../messages/${locale}.json`, import.meta.url), "utf8"),
      ) as Record<string, string>;
      expect(
        Object.keys(messages)
          .filter((key) => key.startsWith("daily."))
          .sort(),
        locale,
      ).toEqual([...keys].sort());
      for (const key of keys) {
        expect(messages[key]?.trim(), `${locale}: ${key}`).toBeTruthy();
        expect(messages[key], `${locale}: ${key}`).not.toMatch(/[{}\r\n<>]/);
      }
      expect(messages["daily.title"], locale).toBe(messages["nav.daily"]);
      expect(messages["daily.ranked"], locale).not.toBe(messages["daily.practice"]);
      expect(messages["daily.local"], locale).not.toBe(messages["daily.syncing"]);
    }
  });

  it("keeps first verified rank, practice, and local-result rules explicit", () => {
    expect(en["daily.rules"]).toBe("Your first verified pass ranks. Later runs are practice.");
    expect(en["daily.local"]).toBe("Saved on this device. This result is not ranked.");
    expect(en["daily.closed"]).toBe("This day has ended. Play for practice.");
  });

  it("supplies optional country controls for the Daily country filter", () => {
    for (const locale of locales) {
      const messages = JSON.parse(
        readFileSync(new URL(`../messages/${locale}.json`, import.meta.url), "utf8"),
      ) as Record<string, string>;
      for (const suffix of ["label", "help", "save", "saved"]) {
        const text = messages[`settings.country.${suffix}`];
        expect(text?.trim(), `${locale}: ${suffix}`).toBeTruthy();
        expect(text).not.toMatch(/[{}\r\n<>]/);
      }
      expect(messages["settings.country.help"], locale).toContain("FR");
    }
    expect(en["settings.country.label"]).toBe("Country code (optional)");
    expect(en["settings.country.help"]).toBe(
      "Use two letters, such as FR. Clear the field to remove the country.",
    );
  });
});
