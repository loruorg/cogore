import { describe, expect, it } from "vitest";
import en from "../../../../../packages/i18n/messages/en.json";
import { translator } from "../../lib/i18n-core";
import { eventLabel, eventLabels } from "./security-events";

const t = translator();

describe("security event labels", () => {
  it("has a catalog text for every known kind", () => {
    for (const [kind, key] of Object.entries(eventLabels)) {
      expect(en, kind).toHaveProperty([key]);
      expect(eventLabel(kind, t)).toBe((en as Record<string, string>)[key]);
    }
  });
  it("shows a plain label for a kind that is not known", () => {
    expect(eventLabel("something.new", t)).toBe("Account activity");
    expect(eventLabel("constructor", t)).toBe("Account activity");
  });
});
