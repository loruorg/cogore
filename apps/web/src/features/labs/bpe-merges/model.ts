export const sample = "banana bandana banana";
export const bytes = (text: string) =>
  Array.from(new TextEncoder().encode(text), (byte) => String.fromCharCode(byte));
export type Pair = { left: string; right: string; count: number };

/** Each character holds one byte. Count overlapping pairs, break ties in text order. */
export function pairs(tokens: readonly string[]) {
  const rows = new Map<string, Pair>();
  tokens.slice(1).forEach((right, index) => {
    const left = tokens[index] ?? "";
    const key = `${left.length}:${left}${right}`;
    const row = rows.get(key);
    if (row) row.count++;
    else rows.set(key, { left, right, count: 1 });
  });
  return [...rows.values()].sort((a, b) => b.count - a.count);
}

export function merge(tokens: readonly string[], { left, right }: Pair) {
  const next: string[] = [];
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i] ?? "";
    if (token === left && tokens[i + 1] === right) {
      next.push(left + right);
      i++;
    } else next.push(token);
  }
  return next;
}

/** A merge can stop inside a UTF-8 character. Show its bytes until it decodes. */
export function label(token: string) {
  const data = Uint8Array.from(token, (c) => c.charCodeAt(0));
  try {
    return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true })
      .decode(data)
      .replaceAll(" ", "·");
  } catch {
    return [...data].map((b) => b.toString(16).toUpperCase().padStart(2, "0")).join(" ");
  }
}
