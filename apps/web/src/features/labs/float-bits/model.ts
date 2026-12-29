export const formats = { "FP8 E4M3": [4, 3], FP16: [5, 10], BF16: [8, 7], FP32: [8, 23] } as const;
export type Format = keyof typeof formats;
export function layout(name: Format) {
  const [exp, fraction] = formats[name];
  const sign = 2 ** (exp + fraction);
  const finite = name === "FP8 E4M3";
  const unit = 2 ** fraction;
  const bias = 2 ** (exp - 1) - 1;
  return {
    exp,
    fraction,
    sign,
    finite,
    unit,
    bias,
    max: sign - (finite ? 2 : unit + 1),
    one: bias * unit,
  };
}
export function decode(name: Format, word: number) {
  const { unit, sign, bias, finite, exp } = layout(name);
  const magnitude = word % sign;
  const exponent = Math.floor(magnitude / unit);
  const tail = magnitude % unit;
  const polarity = word >= sign ? -1 : 1;
  if (finite && magnitude === sign - 1) return Number.NaN;
  if (!finite && exponent === 2 ** exp - 1) return tail ? Number.NaN : polarity * Infinity;
  return polarity * ((exponent ? 1 : 0) + tail / unit) * 2 ** (Math.max(1, exponent) - bias);
}
export function probe(name: Format, word: number) {
  const { sign, max, fraction } = layout(name);
  const value = decode(name, word);
  const next = word === sign || word === 0 ? 1 : word >= sign ? word - 1 : word + 1;
  const gap = decode(name, next) - value;
  // Round to nearest with ties to even. A gap of exactly two is a tie.
  const stuck =
    Number.isFinite(value) &&
    (gap > 2 || (gap === 2 && word % 2 === 0) || (word === max && gap !== Infinity));
  return { value, gap, stuck, first: 2 ** (fraction + 1) };
}

// Compare spacing at the lower edge of the same power-of-two interval.
export function spacing(name: Format, power: number) {
  const { bias, fraction, max } = layout(name);
  if (power > Math.floor(Math.log2(decode(name, max)))) return "Overflow";
  if (power < 1 - bias - fraction) return "Below range";
  return 2 ** (Math.max(power, 1 - bias) - fraction);
}
