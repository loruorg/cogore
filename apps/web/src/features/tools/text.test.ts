import { describe, expect, it } from "vitest";
import { tools } from "./tools";

describe("calculator pages", () => {
  it("starts each text with a section and fits the search result rules", () => {
    for (const { id, title, description, text, faq } of tools) {
      expect(text, id).toMatch(/^## /);
      expect(`${title} | Cogore`.length, id).toBeLessThanOrEqual(60);
      expect(description.length, id).toBeGreaterThanOrEqual(120);
      expect(description.length, id).toBeLessThanOrEqual(155);
      expect(faq.length, id).toBeGreaterThan(1);
    }
  });
});
