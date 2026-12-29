import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import en from "../messages/en.json";
import { locales } from "./index";

it("supplies all public-profile messages in every locale, placeholders only where filled", () => {
  const keys = [
    "title",
    "memberSince",
    "country",
    "concepts",
    "mastered",
    "learning",
    "unknown",
    "subConcepts",
    "stats",
    "levels",
    "stars",
    "daily",
    "duels",
    "xp",
    "streak",
    "recent",
    "noRuns",
    "marks",
    "noMarks",
    "share",
    "unavailable",
    "retry",
    "checking",
    "openLevel",
    "score",
    "shareHelp",
    "card",
    "mark.world",
    "mark.streak",
    "mark.duels",
    "mark.daily",
    "season",
  ].map((key) => `profile.${key}`);
  // The profile page fills these placeholders by name (RET-16 season line, the sub-concept
  // count of a concept board group). Others have none.
  const filled: Record<string, string[]> = {
    "profile.season": ["{season}", "{percent}"],
    "profile.subConcepts": ["{count}"],
  };
  for (const locale of locales) {
    const messages = JSON.parse(
      readFileSync(new URL(`../messages/${locale}.json`, import.meta.url), "utf8"),
    ) as Record<string, string>;
    expect(
      Object.keys(messages)
        .filter((key) => key.startsWith("profile."))
        .sort(),
      locale,
    ).toEqual([...keys].sort());
    for (const key of keys) {
      expect(messages[key]?.trim(), `${locale}: ${key}`).toBeTruthy();
      let rest = messages[key] ?? "";
      for (const placeholder of filled[key] ?? []) {
        expect(rest, `${locale}: ${key}`).toContain(placeholder);
        rest = rest.replaceAll(placeholder, "");
      }
      expect(rest, `${locale}: ${key}`).not.toMatch(/[{}\r\n<>]/);
    }
    expect(
      new Set([
        messages["profile.mastered"],
        messages["profile.learning"],
        messages["profile.unknown"],
      ]).size,
      locale,
    ).toBe(3);
  }
  expect(en["profile.unavailable"]).toBe("This profile is not public.");
  expect(en["profile.shareHelp"]).toBe(
    "The image shows your public profile. If you make the profile private, the share and its preview close.",
  );
  expect([
    en["profile.mark.world"],
    en["profile.mark.streak"],
    en["profile.mark.duels"],
    en["profile.mark.daily"],
  ]).toEqual([
    "Three stars across a world",
    "30-day Daily streak",
    "100 rated duel wins",
    "Daily top 1%",
  ]);
});
