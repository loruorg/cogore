/** A seeded random source: the same seed gives the same sequence on every platform. */
export interface Random {
  /** From 0 to 1, 1 excluded. */
  next(): number;
  pick<T>(items: readonly T[]): T;
  /** A multiple of `step` from `min` to `max`, both included. */
  range(min: number, max: number, step?: number): number;
}

export function seeded(seed: number): Random {
  let state = (Math.imul(seed ^ 0x9e3779b9, 0x85ebca6b) ^ (seed >>> 13)) >>> 0;
  const next = () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed = Math.imul(state ^ (state >>> 15), 1 | state);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
  return {
    next,
    pick(items) {
      const item = items[Math.floor(next() * items.length)];
      if (item === undefined) throw new Error("Nothing to pick from.");
      return item;
    },
    range(min, max, step = 1) {
      const count = Math.floor((max - min) / step + 1e-9) + 1;
      return Number((min + Math.floor(next() * count) * step).toFixed(9));
    },
  };
}
