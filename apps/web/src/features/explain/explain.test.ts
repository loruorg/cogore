import { readStudy } from "@cogore/study/node";
import { describe, expect, it } from "vitest";
import { explainers } from "./explain";
import { readKeys, showNumber, valueAt } from "./player";

describe("lesson motion graphics", () => {
  const lesson = new Map(readStudy().lessons.map((item) => [item.id, item]));

  it.each(explainers.map((item) => [item.id, item] as const))(
    "%s follows the rules",
    (id, item) => {
      const section = lesson.get(item.lesson)?.sections.find(({ title }) => title === item.section);
      expect(section, `${item.lesson} has no section "${item.section}"`).toBeDefined();
      const blocks = section?.text.split(/\n\s*\n/u).length ?? 0;
      expect(item.after ?? blocks).toBeGreaterThan(0);
      expect(item.after ?? blocks).toBeLessThanOrEqual(blocks);
      expect(item.seconds).toBeLessThanOrEqual(8);
      expect(item.art.length + item.css.length).toBeLessThan(12_288);
      // The theme owns the colors, the kit owns the type.
      expect(item.art + item.css).not.toMatch(/#[0-9a-f]{3,8}\b(?!-)|rgb\(|font-size/iu);
      // One clock: every animation has the length of the loop.
      for (const [, value = ""] of item.css.matchAll(/animation:([^;]+);/gu)) {
        expect(value).toContain("var(--loop)");
        expect(value).toContain("infinite");
      }
      for (const [, name = ""] of item.css.matchAll(/@keyframes ([\w-]+)/gu))
        expect(name.startsWith(`${id}-`), `${name} needs the prefix ${id}-`).toBe(true);
      for (const [, name = ""] of item.art.matchAll(/ id="([^"]+)"/gu))
        expect(name.startsWith(`${id}-`), `${name} needs the prefix ${id}-`).toBe(true);
      for (const [, keys = ""] of item.art.matchAll(/data-keys="([^"]+)"/gu)) {
        const places = readKeys(keys).map(([at]) => at);
        expect(places).toEqual([...places].sort((a, b) => a - b));
      }
    },
  );

  it("has one graphic for a section and one file for an ID", () => {
    expect(new Set(explainers.map(({ id }) => id)).size).toBe(explainers.length);
    const places = explainers.map(({ lesson, section }) => `${lesson} ${section}`);
    expect(new Set(places).size).toBe(places.length);
  });

  it("counts between two keys", () => {
    const keys = readKeys("0.2:10 0.6:30 1:30");
    expect([0, 0.2, 0.4, 0.6, 1].map((at) => valueAt(keys, at))).toEqual([10, 10, 20, 30, 30]);
  });

  it("writes numbers as the lesson text does", () => {
    expect(showNumber(1600, 0)).toBe("1,600");
    expect(showNumber(-24, 0)).toBe("\u221224");
    expect(showNumber(-0.2, 0)).toBe("0");
  });
});
