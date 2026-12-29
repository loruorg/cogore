/** Number formats for readouts. Units follow the product rules: 1,000 ms and up in seconds. */
const formats = new Map<string, Intl.NumberFormat>();

function formatter(locale: string, digits: number): Intl.NumberFormat {
  const key = `${locale}:${digits}`;
  let value = formats.get(key);
  if (!value) {
    value = new Intl.NumberFormat(locale, {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    });
    formats.set(key, value);
  }
  return value;
}

export function num(value: number, locale = "en", digits = 0): string {
  return formatter(locale, digits).format(value);
}

/** "43 ms", "1.2 s". Under 10 ms one decimal. */
export function latency(ms: number, locale = "en"): string {
  if (ms >= 1000) return `${num(ms / 1000, locale, 1)} s`;
  if (ms < 10) return `${num(ms, locale, 1)} ms`;
  return `${num(ms, locale)} ms`;
}

export function percent(share: number, locale = "en"): string {
  return `${num(share * 100, locale)}%`;
}

/** Fills `{name}` placeholders. */
export function fill(template: string, values: Record<string, string>): string {
  return template.replace(
    /\{([a-zA-Z][a-zA-Z0-9]*)\}/g,
    (whole, name: string) => values[name] ?? whole,
  );
}

/** Availability with as many decimals as it has nines: 99.9999%, 99.99%, 99%. */
export function nines(value: number, locale: string): string {
  if (value <= 0) return `${num(0, locale)}%`;
  const digits = Math.max(0, Math.min(6, Math.round(-Math.log10(1 - value + 1e-12)) - 2));
  return `${num(value * 100, locale, digits)}%`;
}

/** "1.2 kW". */
export function kilowatts(watts: number, locale = "en"): string {
  return `${num(watts / 1000, locale, 1)} kW`;
}

/** A time in nanoseconds: "1 ns", "90 ns", "75 µs", "1.2 ms". */
export function nanos(ns: number, locale = "en"): string {
  if (ns >= 1_000_000) return latency(ns / 1_000_000, locale);
  if (ns >= 1000) return `${num(ns / 1000, locale, ns < 10_000 ? 1 : 0)} µs`;
  return `${num(ns, locale, ns < 10 && ns % 1 ? 1 : 0)} ns`;
}

const units = new Map<string, Intl.NumberFormat>();

/** A long span in its largest whole unit, in the words of the locale: "12 days", "17 minutes". */
export function span(seconds: number, locale = "en"): string {
  const steps: [Intl.NumberFormatOptions["unit"], number][] = [
    ["year", 365 * 86_400],
    ["day", 86_400],
    ["hour", 3600],
    ["minute", 60],
    ["second", 1],
  ];
  const [unit, size] = steps.find(([, size]) => seconds >= size * 1.5) ?? ["second", 1];
  const key = `${locale}:${unit}`;
  let format = units.get(key);
  if (!format) {
    format = new Intl.NumberFormat(locale, {
      style: "unit",
      unit,
      unitDisplay: "long",
      maximumFractionDigits: 0,
    });
    units.set(key, format);
  }
  return format.format(Math.round(seconds / size));
}
