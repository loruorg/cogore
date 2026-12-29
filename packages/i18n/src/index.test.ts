import { describe, expect, it } from "vitest";
import { formatNumber, localeFromPath, localePath, message } from "./index";

describe("locale routes", () => {
  it("uses English with no prefix and preserves the chosen locale", () => {
    expect(localePath("/play/signal-01", "en")).toBe("/play/signal-01");
    expect(localePath("/play/signal-01", "fr")).toBe("/fr/play/signal-01");
    expect(localeFromPath("/ja/play/signal-01")).toBe("ja");
    expect(localeFromPath("/play/signal-01")).toBe("en");
  });
  it("falls back one key at a time", () => {
    expect(message("play.run", {})).toBe("Run");
    expect(message("play.run", { "play.run": "Lancer" })).toBe("Lancer");
  });
  it("uses Brazilian number formatting for pt", () => {
    expect(formatNumber(1234.5, "pt")).toBe("1.234,5");
  });
});
