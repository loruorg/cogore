import type { Draw } from "./drill.ts";

type Dimension = "bytes" | "flop" | "flop/s" | "bytes/s" | "time" | "watt" | "share" | "money";
interface Unit {
  dimension: Dimension;
  factor: number;
}
const units = new Map<string, Unit>();
const add = (dimension: Dimension, factor: number, ...names: string[]) => {
  for (const name of names) units.set(name, { dimension, factor });
};
const prefixes = [
  ["", 1],
  ["K", 1e3],
  ["M", 1e6],
  ["G", 1e9],
  ["T", 1e12],
  ["P", 1e15],
  ["E", 1e18],
  ["Z", 1e21],
] as const;
for (const [prefix, factor] of prefixes) {
  add("bytes", factor, `${prefix}B`);
  add("bytes/s", factor, `${prefix}B/s`, `${prefix}Bps`);
  add("flop", factor, `${prefix}FLOP`, `${prefix}FLOPs`);
  add("flop/s", factor, `${prefix}FLOP/s`, `${prefix}FLOPS`);
  add("watt", factor, `${prefix}W`);
}
for (const [index, prefix] of ["Ki", "Mi", "Gi", "Ti", "Pi"].entries())
  add("bytes", 1024 ** (index + 1), `${prefix}B`);
add("bytes", 1, "byte", "bytes");
add("time", 1e-9, "ns");
add("time", 1e-6, "us", "µs");
add("time", 1e-3, "ms");
add("time", 1, "s", "sec", "second", "seconds");
add("time", 60, "min", "minute", "minutes");
add("time", 3600, "h", "hr", "hour", "hours");
add("time", 86_400, "d", "day", "days");
add("time", 604_800, "week", "weeks");
add("time", 31_536_000, "year", "years");
add("share", 0.01, "%", "percent");
add("money", 1, "USD", "$");

/** Bare scale words. Lower case `m` stays out: it can be milli, minutes or million. */
const scales: Record<string, number> = {
  k: 1e3,
  K: 1e3,
  M: 1e6,
  mn: 1e6,
  million: 1e6,
  b: 1e9,
  B: 1e9,
  G: 1e9,
  bn: 1e9,
  billion: 1e9,
  T: 1e12,
  t: 1e12,
  tn: 1e12,
  trillion: 1e12,
  P: 1e15,
  E: 1e18,
};

/** The exact name first, so MB and mB never mix. Then the only unit with these letters. */
function unitOf(name: string, dimension?: Dimension): Unit | undefined {
  const exact = units.get(name);
  if (exact) return exact;
  const lower = name.toLowerCase();
  for (const [key, unit] of units)
    if (key.toLowerCase() === lower && (!dimension || unit.dimension === dimension)) return unit;
  return undefined;
}

/** `1,200` has thousands, `1,5` has a decimal comma. */
function digits(source: string): number {
  const grouped = /^\d{1,3}(?:[,_ ]\d{3})+(?:\.\d+)?$/u.test(source);
  const clean = grouped ? source.replace(/[,_ ]/gu, "") : source.replace(",", ".");
  return /^(?:\d+(?:\.\d*)?|\.\d+)$/u.test(clean) ? Number(clean) : Number.NaN;
}
const part = String.raw`(?:\d[\d,_ ]*(?:\.\d+)?|\.\d+)`;
const shape = new RegExp(
  String.raw`^([+-]?)(?:10\^([+-]?\d+)|(${part})(?:e([+-]?\d+)|\s*[x*×]\s*10\s*\^?\s*([+-]?\d+))?)(?:\s*/\s*(${part}))?\s*(\D.*)?$`,
  "iu",
);

/** What the learner typed, in the unit of the answer. Undefined when it is not a number. */
export function readAnswer(source: string, unit: string): number | undefined {
  const typed = source
    .trim()
    .replaceAll("−", "-")
    .replace(/^([+-]?)\s*(?:\$|USD)\s*/iu, "$1");
  const match = typed.match(shape);
  if (!match) return undefined;
  const [, sign, bare, front, power, longPower, under, rest = ""] = match;
  let value = front === undefined ? 1 : digits(front.trim());
  value *= 10 ** Number(power ?? longPower ?? bare ?? 0);
  if (under !== undefined) value /= digits(under.trim());
  if (sign === "-") value = -value;
  if (!Number.isFinite(value)) return undefined;
  const factor = factorOf(rest.trim(), unit);
  return factor === undefined ? undefined : value * factor;
}

function factorOf(rest: string, target: string): number | undefined {
  if (!rest || rest.toLowerCase() === target.toLowerCase()) return 1;
  const wanted = units.get(target);
  const named = unitOf(rest, wanted?.dimension);
  if (named && wanted && named.dimension === wanted.dimension) return named.factor / wanted.factor;
  // A share for a plain ratio: 25% is 0.25.
  if (named?.dimension === "share" && !target) return named.factor;
  // "500 M" of bytes means megabytes, for a target in GB too.
  const scale = scales[rest];
  if (scale !== undefined) {
    const letter = /^[KMGTPE]$/iu.test(rest);
    return letter &&
      wanted &&
      ["bytes", "bytes/s", "flop", "flop/s", "watt"].includes(wanted.dimension)
      ? scale / wanted.factor
      : scale;
  }
  // "1.2 billion tokens", "7B parameters".
  const [first = "", ...others] = rest.split(/\s+/u);
  const tail = others.join(" ").toLowerCase();
  if (tail && scales[first] !== undefined && !wanted && sameWord(tail, target))
    return scales[first];
  if (!wanted && sameWord(rest.toLowerCase(), target)) return 1;
  return undefined;
}
const sameWord = (a: string, b: string) =>
  a.replace(/s$/u, "") === b.toLowerCase().replace(/s$/u, "");

export type Grade = "right" | "close" | "wrong";
/** `close` is the right power of ten: less than a factor of 3.2 away, with the right sign. */
export function gradeAnswer(value: number, draw: Pick<Draw, "answer" | "tolerance">): Grade {
  const { answer, tolerance } = draw;
  // The small extra lets an answer sit exactly on the edge of the tolerance.
  if (Math.abs(value - answer) <= Math.abs(answer) * tolerance + 1e-9 * Math.abs(answer))
    return "right";
  if (value === 0 || Math.sign(value) !== Math.sign(answer)) return "wrong";
  return Math.abs(Math.log10(value / answer)) < 0.5 ? "close" : "wrong";
}
