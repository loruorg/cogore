/** 1234567 is "1.23M"; 0.00012 is "0.00012". Three significant digits. */
export function short(value: number): string {
  const size = Math.abs(value);
  for (const [unit, scale] of [
    ["T", 1e12],
    ["B", 1e9],
    ["M", 1e6],
    ["K", 1e4],
  ] as const)
    if (size >= scale)
      return `${Number((value / (unit === "K" ? 1e3 : scale)).toPrecision(3))}${unit}`;
  return size && size < 1e-4 ? value.toExponential(1) : String(Number(value.toPrecision(3)));
}
export const percent = (share: number, digits = 0) => `${(share * 100).toFixed(digits)}%`;
/** Decimal bytes: 1.5e9 is "1.5 GB". */
export function bytes(value: number): string {
  for (const [unit, scale] of [
    ["PB", 1e15],
    ["TB", 1e12],
    ["GB", 1e9],
    ["MB", 1e6],
    ["kB", 1e3],
  ] as const)
    if (Math.abs(value) >= scale) return `${Number((value / scale).toPrecision(3))} ${unit}`;
  return `${Math.round(value)} B`;
}
export function duration(seconds: number): string {
  for (const [unit, scale] of [
    ["days", 86400],
    ["h", 3600],
    ["min", 60],
    ["s", 1],
    ["ms", 1e-3],
    ["us", 1e-6],
  ] as const)
    if (Math.abs(seconds) >= scale) return `${Number((seconds / scale).toPrecision(3))} ${unit}`;
  return `${Number((seconds / 1e-9).toPrecision(3))} ns`;
}
