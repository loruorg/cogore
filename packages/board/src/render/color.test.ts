import { expect, it } from "vitest";
import { houseThemes } from "../../../ui/src/themes";
import { boardColor } from "./color";

it("decodes every house token without a document or canvas", () => {
  for (const theme of houseThemes)
    for (const css of Object.values(theme.colors)) {
      const packed = Number.parseInt(css.slice(1), 16);
      expect(boardColor(css)).toEqual([
        ((packed >>> 16) & 255) / 255,
        ((packed >>> 8) & 255) / 255,
        (packed & 255) / 255,
        1,
      ]);
    }
});

it("keeps sRGB bytes and alpha in short, long and functional colors", () => {
  for (const [css, bytes] of [
    ["#abc", [170, 187, 204, 255]],
    ["#AbC8", [170, 187, 204, 136]],
    [" #10203040 ", [16, 32, 48, 64]],
    ["rgb(16, 32, 48)", [16, 32, 48, 255]],
    ["rgba(16,32,48,0.5)", [16, 32, 48, 128]],
    ["rgb(100% 0% 20% / 50%)", [255, 0, 51, 128]],
    ["rgb(-1 300 2e1 / 120%)", [0, 255, 20, 255]],
    ["transparent", [0, 0, 0, 0]],
  ] as const)
    expect(
      boardColor(css).map((value) => Math.round(value * 255)),
      css,
    ).toEqual(bytes);
});

it("rejects unresolved and malformed colors without a drawing fallback", () => {
  for (const css of [
    "",
    "var(--chip)",
    "#12345",
    "#gggggg",
    "rgb(1,2)",
    "rgb(1 2 3 /)",
    "rgb(1 2 3 / .5 / .5)",
    "rgb(1, 2, 3 / .5)",
    "rgb(1,,3)",
    "rgb(NaN 0 0)",
    "rgb(1e999 0 0)",
  ])
    expect(() => boardColor(css), css).toThrow("resolved sRGB");
});

it("rejects a very long channel in linear time", () => {
  const css = `rgb(${"0".repeat(200_000)}x 0 0)`;
  const start = performance.now();
  expect(() => boardColor(css)).toThrow("resolved sRGB");
  expect(performance.now() - start).toBeLessThan(1_000);
});
