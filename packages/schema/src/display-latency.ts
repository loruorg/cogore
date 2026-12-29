/** C-12 display units. Never use a decoded gauge for a physical calculation. */
export type DisplayVersion = 1 | 2;

function invalid(): never {
  throw new Error("Invalid display latency.");
}

function word(value: number): void {
  if (!Number.isInteger(value) || value < 0 || value > 65535) invalid();
}

/** Used by the legacy JSON adapter. New native packets already contain this word. */
export function encodeLatencyNs(ns: number): number {
  if (!Number.isFinite(ns) || ns < 0) invalid();
  return Math.min(65535, Math.floor(256 * Math.log2(1 + ns) + 0.5));
}

/** Version 1 uses tenths of ms. Version 2 uses round(256 * log2(1 + ns)). */
export function decodeLatencyNs(value: number, version: DisplayVersion): number {
  word(value);
  if (version === 1) return value * 100_000;
  if (version === 2) return 2 ** (value / 256) - 1;
  return invalid();
}

/** The old text adapter has only tenths-of-ms precision. Preserve old words exactly. */
export function latencyToLegacyTenths(value: number, version: DisplayVersion): number {
  const ns = decodeLatencyNs(value, version);
  return version === 1 ? value : Math.min(65535, Math.trunc(ns / 100_000));
}
