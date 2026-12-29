import { expect, it } from "vitest";
import { decode, layout, probe, spacing } from "./model";

it("includes subnormals, signed zero and reserved words", () => {
  expect(decode("FP16", 1)).toBe(2 ** -24);
  expect(decode("FP16", 32768)).toBe(-0);
  expect(decode("FP16", 31744)).toBe(Infinity);
  expect(decode("FP8 E4M3", 126)).toBe(448);
  expect(decode("FP8 E4M3", 127)).toBeNaN();
  expect(decode("FP32", 0x3f800000)).toBe(1);
});
it("rounds midpoint additions to an even last bit", () => {
  const { one, unit } = layout("BF16");
  expect(probe("BF16", one + 8 * unit)).toMatchObject({ value: 256, gap: 2, stuck: true });
  expect(probe("BF16", one + 8 * unit + 1).stuck).toBe(false);
  expect(probe("FP16", layout("FP16").max).stuck).toBe(true);
  expect(probe("FP32", layout("FP32").one).gap).toBe(2 ** -23);
});

it("compares the spacing at the same exponent", () => {
  expect(spacing("FP16", -20)).toBe(2 ** -24);
  expect(spacing("FP8 E4M3", 9)).toBe("Overflow");
  expect(spacing("FP32", 4)).toBe(2 ** -19);
});
