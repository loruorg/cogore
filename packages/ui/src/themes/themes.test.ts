import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { colorVisionDistance, colorVisionMatrices, contrastRatio } from "./contrast";
import { houseThemes, themeVariables } from "./index";

it("checks known contrast endpoints and rejects invalid colors", () => {
  expect(contrastRatio("#ffffff", "#000000")).toBe(21);
  expect(contrastRatio("#777777", "#777777")).toBe(1);
  expect(() => contrastRatio("red", "#ffffff")).toThrow();
  expect(colorVisionDistance("#777777", "#777777", "protanopia")).toBe(0);
});

describe.each(houseThemes)("$name", (theme) => {
  const c = theme.colors;
  it("meets text contrast on every UI surface and state", () => {
    for (const bg of [c.mask, c["mask-raised"], c["mask-sunken"]]) {
      for (const fg of [c.silk, c["silk-muted"], theme.link, theme.failInk, theme.rewardInk])
        expect(contrastRatio(fg, bg), `${fg} on ${bg}`).toBeGreaterThanOrEqual(4.5);
    }
    for (const bg of [theme.primary, theme.primaryHover, theme.primaryPress])
      expect(contrastRatio(theme.primaryForeground, bg), `primary ${bg}`).toBeGreaterThanOrEqual(
        4.5,
      );
    expect(contrastRatio(c["chip-ink"], c.chip)).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(theme.accentForeground, c["copper-hot"])).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(theme.onReward, theme.reward)).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(c.chip, c.hot)).toBeGreaterThanOrEqual(4.5);
  });
  it("keeps board marks and focus rings distinct from their grounds", () => {
    for (const token of ["copper", "pad", "signal", "ok", "warn", "hot", "fail"] as const)
      for (const bg of [c.mask, c.chip])
        expect(contrastRatio(c[token], bg), `${token} on ${bg}`).toBeGreaterThanOrEqual(3);
    for (const bg of [c.mask, c["mask-raised"], c["mask-sunken"], c.chip])
      expect(contrastRatio(c["copper-hot"], bg), `focus on ${bg}`).toBeGreaterThanOrEqual(3);
  });
  it("separates each state under Machado 2009 at full severity", () => {
    const states = ["ok", "warn", "hot", "fail"] as const;
    for (const model of Object.keys(colorVisionMatrices))
      for (const [i, first] of states.entries())
        for (const second of states.slice(i + 1))
          expect(
            colorVisionDistance(c[first], c[second], model),
            `${model}: ${first}/${second}`,
          ).toBeGreaterThanOrEqual(0.08);
  });
  it("matches the first-paint CSS before JavaScript loads", () => {
    const css = readFileSync(new URL("../tokens.css", import.meta.url), "utf8");
    const block =
      theme.appearance === "dark"
        ? css.split("}")[0]
        : css.split(":root:not([data-theme]) {")[1]?.split("}")[0];
    expect(block).toBeDefined();
    for (const [key, value] of Object.entries(themeVariables(theme))) {
      if (key === "--grain-opacity" && theme.appearance === "light") continue;
      expect(block).toContain(`${key}: ${value};`);
    }
  });
});
