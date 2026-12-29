import { describe, expect, it } from "vitest";
import glossary from "../glossary.json";
import { locales } from "./index";

describe("engineering glossary", () => {
  it("keeps one complete term set in each supported locale", () => {
    expect(Object.keys(glossary).sort()).toEqual([...locales].sort());
    const terms = Object.keys(glossary.en).sort();
    expect(terms).toHaveLength(40);
    for (const locale of locales) {
      expect(Object.keys(glossary[locale]).sort(), locale).toEqual(terms);
      for (const term of Object.values(glossary[locale])) {
        expect(term.trim()).toBe(term);
        expect(term.length).toBeGreaterThan(0);
        expect(term.length).toBeLessThanOrEqual(80);
        expect(term).not.toContain("\u2014");
      }
      for (const unit of ["TTL", "p99", "RPO", "RTO"] as const) {
        expect(glossary[locale][unit]).toBe(unit);
      }
    }
  });
});
