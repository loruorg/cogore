import { describe, expect, it } from "vitest";
import { noticeLanguage } from "./notice-language";

describe("Notice language selection", () => {
  it("uses the checked account locale on canonical Settings", () => {
    expect(noticeLanguage("/settings", "de")).toBe("de");
    expect(noticeLanguage("/settings", "ru")).toBe("ru");
  });
  it("preserves an explicit supported route locale", () => {
    expect(noticeLanguage("/en/settings", "de")).toBe("en");
    expect(noticeLanguage("/ru/settings", "de")).toBe("ru");
  });
  it("keeps unknown and test-only locales out of product module selection", () => {
    expect(noticeLanguage("/settings", "en-XA")).toBe("en");
    expect(noticeLanguage("/settings", "../de")).toBe("en");
    expect(noticeLanguage("/en-XA/settings", "de")).toBe("de");
  });
});
