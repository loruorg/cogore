import { day } from "@cogore/study/review";

/** `10 min`, `5 days`, `3 mths`: the time until a card comes back, in the page language. */
export function interval(ms: number, tag: string): string {
  const units: [string, number, number][] = [
    ["minute", 60_000, 60],
    ["hour", 3_600_000, 24],
    ["day", day, 45],
    ["month", 30.44 * day, 18],
    ["year", 365.25 * day, Number.POSITIVE_INFINITY],
  ];
  for (const [unit, size, limit] of units) {
    const value = ms / size;
    if (value >= limit) continue;
    const digits = unit === "year" && value < 10 ? 1 : 0;
    return new Intl.NumberFormat(tag, {
      style: "unit",
      unit,
      unitDisplay: "short",
      maximumFractionDigits: digits,
    }).format(Math.max(1, digits ? value : Math.round(value)));
  }
  return "";
}
