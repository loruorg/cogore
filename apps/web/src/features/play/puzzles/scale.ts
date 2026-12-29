/**
 * Log scales and unit text for answer puzzles: the Estimate ruler and the time
 * bars of the Order worked answer. Every mark is ten times the mark before it.
 */

/** A range of whole powers of ten: 10^lo to 10^hi. */
export type LogDomain = { lo: number; hi: number };

const seconds: Record<string, number> = {
  ps: 1e-12,
  ns: 1e-9,
  us: 1e-6,
  µs: 1e-6,
  μs: 1e-6,
  ms: 1e-3,
  s: 1,
  sec: 1,
  second: 1,
  seconds: 1,
};

/** Units as the level data writes them, as the player reads them. */
export function unitText(unit: string): string {
  if (unit === "us") return "µs";
  if (unit === "USD/month") return "USD/mo";
  return unit;
}

const plurals = new Set(["hosts", "requests", "instances", "days", "minutes", "seconds"]);

/** The unit for `value`: "1 host", "3 hosts". */
export function unitFor(value: number, unit: string): string {
  const text = unitText(unit);
  return value === 1 && plurals.has(text) ? text.slice(0, -1) : text;
}

/** Seconds per one of `unit`, or null when the unit is not a short time unit. */
export function secondsPer(unit: string): number | null {
  return seconds[unit.trim()] ?? null;
}

/** A plain number with at most `digits` significant digits and thousands separators. */
export function formatNumber(value: number, digits = 4): string {
  if (!Number.isFinite(value)) return "";
  if (value === 0) return "0";
  const magnitude = Math.abs(value);
  if (magnitude < 1e-6 || magnitude >= 1e15) return value.toExponential(2).replace("e+", "e");
  return value.toLocaleString("en", { maximumSignificantDigits: digits });
}

const timeSteps = [
  [1, "s"],
  [1e-3, "ms"],
  [1e-6, "µs"],
  [1e-9, "ns"],
  [1e-12, "ps"],
] as const;

/** A time in the largest unit that keeps the number at 1 or more: 0.0001 s is "100 µs". */
export function formatTime(value: number, digits = 3): string {
  if (!Number.isFinite(value) || value <= 0) return `0 s`;
  for (const [size, name] of timeSteps)
    if (value >= size * 0.9995) return `${formatNumber(value / size, digits)} ${name}`;
  return `${formatNumber(value / 1e-12, digits)} ps`;
}

/** A value with its unit: time units pick the clearest unit, other units stay as they are. */
export function formatQuantity(value: number, unit: string, keepUnit = false): string {
  const per = secondsPer(unit);
  if (per !== null && !keepUnit) return formatTime(value * per);
  const text = unitFor(value, unit);
  return text ? `${formatNumber(value)} ${text}` : formatNumber(value);
}

const superscript: Record<string, string> = {
  "-": "⁻",
  "0": "⁰",
  "1": "¹",
  "2": "²",
  "3": "³",
  "4": "⁴",
  "5": "⁵",
  "6": "⁶",
  "7": "⁷",
  "8": "⁸",
  "9": "⁹",
};
const compact = new Intl.NumberFormat("en", { notation: "compact" });

/** The label of the mark at 10^power of `unit`: "1 µs", "100 ms", "10K", "0.01". */
export function decadeLabel(power: number, unit: string): string {
  const per = secondsPer(unit);
  if (per !== null) return formatTime(10 ** power * per);
  if (power >= 4) return compact.format(10 ** power);
  if (power >= -3) return (10 ** power).toLocaleString("en", { maximumFractionDigits: 3 });
  return `10${String(power)
    .split("")
    .map((digit) => superscript[digit] ?? digit)
    .join("")}`;
}

/** True when a label at 10^power should stay on a narrow scale: 1, 1,000, 1M; 1 ns, 1 µs, 1 ms. */
export const majorDecade = (power: number) => ((power % 3) + 3) % 3 === 0;

/** Position of `value` on the domain, from 0 (left) to 1 (right), clamped. */
export function logPosition(value: number, domain: LogDomain): number {
  if (!(value > 0) || domain.hi <= domain.lo) return 0;
  const position = (Math.log10(value) - domain.lo) / (domain.hi - domain.lo);
  return Math.min(1, Math.max(0, position));
}

/** The value at `position` (0 to 1) on the domain. */
export function logValue(position: number, domain: LogDomain): number {
  const clamped = Math.min(1, Math.max(0, position));
  return 10 ** (domain.lo + clamped * (domain.hi - domain.lo));
}

/** The smallest domain that holds every positive value, with `pad` powers of ten each side. */
export function domainFor(values: readonly number[], pad = 0): LogDomain {
  const powers = values.filter((value) => value > 0).map((value) => Math.log10(value));
  if (powers.length === 0) return { lo: 0, hi: 1 };
  const lo = Math.floor(Math.min(...powers) + 1e-9) - pad;
  let hi = Math.ceil(Math.max(...powers) - 1e-9) + pad;
  if (hi <= lo) hi = lo + 1;
  return { lo, hi };
}

/** Every whole power of ten in the domain. */
export function decades(domain: LogDomain): number[] {
  const out: number[] = [];
  for (let power = domain.lo; power <= domain.hi; power++) out.push(power);
  return out;
}

const hash = (text: string) => {
  let value = 2166136261;
  for (const character of text)
    value = Math.imul(value ^ (character.codePointAt(0) ?? 0), 16777619);
  return value >>> 0;
};

/**
 * The Estimate ruler: 6 to 9 powers of ten around the answer (4 or more for a small count).
 * The answer never sits at the center: the margins on each side change from level to level
 * (2 to 4 powers), so the ruler does not tell the answer.
 */
export function rulerDomain(answer: number, seed: string, unit = ""): LogDomain {
  const power = answer > 0 && Number.isFinite(answer) ? Math.log10(answer) : 0;
  const mix = hash(seed);
  const below = 2 + (mix % 3);
  const above = 2 + ((mix >>> 3) % 3);
  let lo = Math.floor(power + 1e-9) - below;
  let hi = Math.ceil(power - 1e-9) + above;
  if (hi - lo < 6) hi = lo + 6;
  // A count of whole things starts at 1 and keeps its top near the answer: 3 hosts gets
  // 1 to 10,000, not 1 to 100M. A share ends at 100 percent.
  if (COUNTS.has(unit) && lo < 0) {
    lo = 0;
    hi = Math.max(hi, 4);
  }
  if (unit === "percent" && hi > 2) {
    lo -= hi - 2;
    hi = 2;
  }
  return { lo, hi };
}
const COUNTS = new Set(["hosts", "instances", "requests"]);

/** A value from the ruler: two significant digits, so the field shows 1,200, not 1,187.3. */
export function roundValue(value: number): number {
  if (!(value > 0) || !Number.isFinite(value)) return 0;
  return Number(value.toPrecision(2));
}

/** The values that count as right within a band: answer × (1 − band) to answer × (1 + band). */
export function bandRange(answer: number, band: number): [number, number] {
  return [answer * (1 - band), answer * (1 + band)];
}

/** Relative error of an estimate, as the grader counts it. */
export function relativeError(value: number, answer: number): number {
  return Math.abs(value - answer) / Math.max(Math.abs(answer), 1e-12);
}
