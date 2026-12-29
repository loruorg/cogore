const superscripts = "⁰¹²³⁴⁵⁶⁷⁸⁹";
const raised = (power: number) =>
  (power < 0 ? "⁻" : "") +
  [...String(Math.abs(power))].map((digit) => superscripts[Number(digit)]).join("");
const names = [
  [1e12, "trillion"],
  [1e9, "billion"],
  [1e6, "million"],
] as const;
const plain = (value: number, digits: number) =>
  value.toLocaleString("en-US", { maximumSignificantDigits: digits });

/** A number for reading: 4,096, 0.052, 70.6 billion, 3.8 × 10²⁵. */
export function num(value: number, digits = 3): string {
  const size = Math.abs(value);
  if (size === 0) return "0";
  if (size >= 1e15 || size < 1e-3) {
    let power = Math.floor(Math.log10(size));
    let front = Number((value / 10 ** power).toPrecision(digits));
    if (Math.abs(front) >= 10) {
      front /= 10;
      power += 1;
    }
    return front === 1 ? `10${raised(power)}` : `${front} × 10${raised(power)}`;
  }
  for (const [scale, name] of names)
    if (Number(size.toPrecision(digits)) >= scale) return `${plain(value / scale, digits)} ${name}`;
  return Number.isInteger(value) ? value.toLocaleString("en-US") : plain(value, digits);
}

/** A number with its unit: 12%, 80 GB. */
export function amount(value: number, unit: string, digits = 3): string {
  if (!unit) return num(value, digits);
  return unit === "%" ? `${num(value, digits)}%` : `${num(value, digits)} ${unit}`;
}

/** Bytes in the unit that reads best: 131 KB, 1.18 MB. */
export function bytes(value: number): string {
  const [scale, unit] =
    value >= 1e9 ? [1e9, "GB"] : value >= 1e6 ? [1e6, "MB"] : value >= 1e3 ? [1e3, "KB"] : [1, "B"];
  return amount(value / Number(scale), String(unit));
}
