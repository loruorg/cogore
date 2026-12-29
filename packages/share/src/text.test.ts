import { expect, it } from "vitest";
import de from "../../i18n/messages/de.json";
import en from "../../i18n/messages/en.json";
import ja from "../../i18n/messages/ja.json";
import ru from "../../i18n/messages/ru.json";
import { formatShareText, type ShareTextInput } from "./text";

const daily: ShareTextInput = {
  kind: "daily",
  dailyDate: "2026-12-29",
  locale: "en",
  title: "Daily",
  pass: true,
  stars: 2,
  p99Ms: 84,
  costUsdMonth: 38,
  parts: 7,
  topPercent: 18,
  url: "https://cogore.com/d/142",
};

it("matches the daily and level share examples byte for byte", () => {
  expect(formatShareText(daily, en)).toBe(
    "Cogore Daily, Dec 29, 2026 · passed ★★☆\np99 84 ms · 38 USD/mo · 7 parts\n▰▰▰▰▰▰▰▰▱▱ top 18%\ncogore.com/d/142",
  );
  expect(
    formatShareText(
      {
        ...daily,
        kind: "level",
        title: "Two boxes, one checkout",
        stars: 3,
        p99Ms: 61,
        costUsdMonth: 22,
        url: "https://cogore.com/l/two-boxes-checkout",
      },
      en,
    ),
  ).toBe(
    'I passed "Two boxes, one checkout" on Cogore ★★★\np99 61 ms · 22 USD/mo\ncogore.com/l/two-boxes-checkout',
  );
});

it("removes stars and rank from a failed daily", () => {
  expect(formatShareText({ ...daily, pass: false, stars: 0 }, en)).toBe(
    "Cogore Daily, Dec 29, 2026 · failed\np99 84 ms · 38 USD/mo · 7 parts\ncogore.com/d/142",
  );
});

it("uses German numbers and catalog text", () => {
  expect(
    formatShareText({ ...daily, locale: "de", p99Ms: 1234, costUsdMonth: 38.5, parts: 1 }, de),
  ).toBe(
    "Cogore Daily, 29.12.2026 · bestanden ★★☆\np99 1,2 s · 38,50 USD/mo · 1 Bauteil\n▰▰▰▰▰▰▰▰▱▱ Top 18%\ncogore.com/d/142",
  );
});

it("uses Japanese catalog text", () => {
  expect(formatShareText({ ...daily, locale: "ja" }, ja)).toBe(
    "Cogore デイリー 2026/12/29 · クリア ★★☆\np99 84 ms · 38 USD/mo · 7 個のパーツ\n▰▰▰▰▰▰▰▰▱▱ 上位 18%\ncogore.com/d/142",
  );
});

it("uses the language plural rule and bounds the rank bar", () => {
  expect(formatShareText({ ...daily, locale: "ru", parts: 5 }, ru)).toContain("5 компонентов");
  expect(formatShareText({ ...daily, locale: "ru", parts: 2 }, ru)).toContain("2 компонента");
  expect(formatShareText({ ...daily, topPercent: 0 }, en)).toContain("▰".repeat(10));
  expect(formatShareText({ ...daily, topPercent: 100 }, en)).toContain("▱".repeat(10));
  expect(() => formatShareText({ ...daily, topPercent: 101 }, en)).toThrow();
  expect(() => formatShareText({ ...daily, p99Ms: Number.NaN }, en)).toThrow();
});

it("keeps ghost links and rejects credentials or unsafe schemes", () => {
  expect(
    formatShareText(
      { ...daily, kind: "challenge", title: "Mail", url: "https://cogore.com/l/mail?vs=run123" },
      en,
    ),
  ).toContain('Cogore Challenge "Mail" · passed ★★☆');
  expect(formatShareText({ ...daily, url: "https://cogore.com/l/mail?vs=run123" }, en)).toContain(
    "cogore.com/l/mail?vs=run123",
  );
  expect(() => formatShareText({ ...daily, url: "javascript:alert(1)" }, en)).toThrow();
  expect(() =>
    formatShareText({ ...daily, url: "https://user:secret@cogore.com/d/142" }, en),
  ).toThrow();
});

it("permits local browser proof URLs without permitting other clear-text sites", () => {
  expect(formatShareText({ ...daily, url: "http://localhost:4345/s/abcdef" }, en)).toContain(
    "localhost:4345/s/abcdef",
  );
  expect(() => formatShareText({ ...daily, url: "http://example.test/s/abcdef" }, en)).toThrow();
});
