/**
 * Number words for the numbers page. No data imports: the compare island loads this file
 * in the browser.
 */

export type TimeUnit = "ns" | "us" | "ms" | "s";

/** The unit a time shows in: the largest unit that keeps the number at 1 or more. */
export function timeUnit(ms: number): TimeUnit {
  if (ms < 0.001) return "ns";
  if (ms < 1) return "us";
  if (ms < 1000) return "ms";
  return "s";
}
const scale: Record<TimeUnit, number> = { ns: 1e-6, us: 1e-3, ms: 1, s: 1000 };
const symbol: Record<TimeUnit, string> = { ns: "ns", us: "µs", ms: "ms", s: "s" };

/** "9.8 ns", "75 µs", "1.5 ms", "90 s": at most 3 significant digits. */
export function timeText(ms: number, locale = "en", unit: TimeUnit = timeUnit(ms)): string {
  const value = ms / scale[unit];
  const digits = value >= 100 ? 0 : value >= 10 ? 1 : 2;
  const number = new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(
    Number(value.toFixed(digits)),
  );
  return `${number} ${symbol[unit]}`;
}

/** "20 to 40 ms": a range shares its unit when both ends use the same one. */
export function rangeText(min: number, max: number, locale = "en"): { min: string; max: string } {
  const low = timeUnit(min);
  const high = timeUnit(max);
  const lower = timeText(min, locale, low);
  return {
    min: low === high ? lower.slice(0, lower.lastIndexOf(" ")) : lower,
    max: timeText(max, locale, high),
  };
}

/** A ratio for a sentence: one decimal under 10, whole above, 2 significant digits past 1,000. */
export function ratioText(ratio: number, locale = "en"): string {
  const format = (value: number, digits: number) =>
    new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(value);
  if (ratio < 10) return format(Math.round(ratio * 10) / 10, 1);
  if (ratio < 1000) return format(Math.round(ratio), 0);
  const power = 10 ** (Math.floor(Math.log10(ratio)) - 1);
  return format(Math.round(ratio / power) * power, 0);
}

/** Log gap between two times, in decades. The ladder spaces its steps by this. */
export const decades = (from: number, to: number) => Math.max(0, Math.log10(to / from));

/** "3.35 TB/s", "400 Gb/s": bytes for memory, bits for links. */
export function rateText(value: number, bytes: boolean, locale = "en"): string {
  const steps = bytes
    ? ([
        [1e12, "TB/s"],
        [1e9, "GB/s"],
        [1e6, "MB/s"],
      ] as const)
    : ([
        [1e12, "Tb/s"],
        [1e9, "Gb/s"],
        [1e6, "Mb/s"],
      ] as const);
  const [size, unit] = steps.find(([size]) => value >= size) ?? steps[steps.length - 1];
  const amount = new Intl.NumberFormat(locale, { maximumFractionDigits: 2 }).format(value / size);
  return `${amount} ${unit}`;
}

/** Prices keep every digit that matters: 16, 0.015, 0.0004. */
export function usdText(usd: number, locale = "en"): string {
  return new Intl.NumberFormat(locale, { maximumFractionDigits: 6 }).format(usd);
}

/** "2 m", "2 km": a placement length for a step name. */
export function lengthText(meters: number, locale = "en"): string {
  const format = (value: number) =>
    new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(value);
  return meters >= 1000 ? `${format(meters / 1000)} km` : `${format(meters)} m`;
}

/** A step name inside an English sentence: "main memory read", but "L1 cache read". */
export function inSentence(name: string, locale: string): string {
  if (!locale.startsWith("en") || !/^[A-Z][a-z]/.test(name)) return name;
  return name.charAt(0).toLowerCase() + name.slice(1);
}

export interface CompareStep {
  name: string;
  time: string;
  ms: number;
}
export interface CompareText {
  hint: string;
  one: string;
  result: string;
  same: string;
}
const fill = (text: string, values: Record<string, string>) =>
  text.replace(/\{(\w+)\}/g, (whole, name: string) => values[name] ?? whole);

/** The compare line for zero, one or two picked steps. */
export function compareLine(picked: readonly CompareStep[], text: CompareText, locale: string) {
  const [first, second] = picked;
  if (!first) return text.hint;
  if (!second) return fill(text.one, { step: first.name, time: first.time });
  const [fast, slow] = first.ms <= second.ms ? [first, second] : [second, first];
  const ratio = slow.ms / fast.ms;
  if (ratio < 1.05) return fill(text.same, { a: fast.name, b: inSentence(slow.name, locale) });
  return fill(text.result, {
    fast: fast.name,
    slow: inSentence(slow.name, locale),
    ratio: ratioText(ratio, locale),
  });
}
