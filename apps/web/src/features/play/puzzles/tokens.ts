/**
 * The inputs of a brief as tokens: "40 times at 100 ns each" shows 40 and
 * 100 ns as small number chips, so the player sees which numbers matter.
 */
export type BriefPart = { text: string; number: boolean };

// A number: 7,200 or 7.200 or 7 200 (narrow spaces), 0.5, 0:40, 7/8. Not inside a word (H100).
const numberPattern =
  /(?<![\p{L}\p{N}_.,])\d{1,3}(?:[\u00a0\u202f]\d{3})+(?![\p{N}])|(?<![\p{L}\p{N}_.,])\d+(?:[.,]\d+)*(?::\d\d|\/\d+)?/gu;
const scaleWords = "million|billion|thousand|trillion";
const unitSymbols = [
  "ps|ns|µs|μs|us|ms|s|sec|seconds?|minutes?|min|hours?|h|days?|weeks?|months?|years?",
  "km|m|cm|mm|nm",
  "b|bytes?|kb|kib|mb|mib|gb|gib|tb|tib|pb|bits?|kbit|mbit|gbit|tbit|kbps|mbps|gbps",
  "%|percent|usd|eur|rps|qps|vcpus?|cpus?|cores?|gpus?|ghz|mhz|hz|w|kw",
].join("|");
// The unit right after a number: a short symbol, or any rate written with a slash.
const unitPattern = new RegExp(
  `^(?:[\\s\\u00a0\\u202f]|-)?(?:(?:${scaleWords})(?![\\p{L}]))?(?:[\\s\\u00a0\\u202f]?(?:[\\p{L}µμ]+\\/[\\p{L}µμ]+(?:-[\\p{L}]+)?|(?:${unitSymbols})(?![\\p{L}\\p{N}/])))?`,
  "iu",
);

/** Splits a brief into plain text and number tokens (with their unit when one follows). */
export function briefParts(text: string): BriefPart[] {
  const parts: BriefPart[] = [];
  let last = 0;
  for (const match of text.matchAll(numberPattern)) {
    const start = match.index ?? 0;
    if (start < last) continue;
    let end = start + match[0].length;
    const unit = unitPattern.exec(text.slice(end));
    // Keep a unit only when it has letters or a sign: never a bare space or hyphen.
    if (unit?.[0] && /[\p{L}%]/u.test(unit[0])) end += unit[0].length;
    if (start > last) parts.push({ text: text.slice(last, start), number: false });
    parts.push({ text: text.slice(start, end), number: true });
    last = end;
  }
  if (last < text.length) parts.push({ text: text.slice(last), number: false });
  return parts;
}
